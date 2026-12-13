use crate::dsp::MicDsp;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_virtual: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevicesResponse {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
    pub selected_input: Option<String>,
    pub selected_output: Option<String>,
    pub routing_active: bool,
    pub has_virtual_cable: bool,
}

struct SharedState {
    dsp: MicDsp,
    mic_ring: VecDeque<f32>,
    output_sample_rate: u32,
    sb_samples: Vec<f32>,
    sb_pos: usize,
    sb_playing: bool,
    sb_volume: f32,
    mic_muted: bool,
    hear_voice: bool,
    monitor_ring: VecDeque<f32>,
    recording: bool,
    recorded_samples: Vec<f32>,
    routing_active: bool,
    output_is_virtual: bool,
    last_error: Option<String>,
}

enum EngineCmd {
    ListDevices {
        reply: Sender<AudioDevicesResponse>,
    },
    Start {
        input_name: String,
        output_name: String,
        reply: Sender<Result<(), String>>,
    },
    Stop {
        reply: Sender<()>,
    },
}

pub struct AudioEngine {
    shared: Arc<Mutex<SharedState>>,
    cmd_tx: Sender<EngineCmd>,
}

fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("MicQualityChanger")
}

fn routing_file() -> PathBuf {
    data_dir().join("routing.txt")
}

pub fn save_routing_selection(input: &str, output: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(routing_file(), format!("{}|{}", input, output));
}

pub fn load_routing_selection() -> (Option<String>, Option<String>) {
    if let Ok(content) = std::fs::read_to_string(routing_file()) {
        if let Some((i, o)) = content.split_once('|') {
            let inp = i.trim().to_string();
            let out = o.trim().to_string();
            return (
                if inp.is_empty() { None } else { Some(inp) },
                if out.is_empty() { None } else { Some(out) },
            );
        }
    }
    (None, None)
}

fn is_virtual_device_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("cable") || lower.contains("virtual") || lower.contains("voicemeeter")
}

fn resample_linear(samples: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((samples.len() as f64) / ratio).ceil() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = samples.get(idx).copied().unwrap_or(0.0);
        let s1 = samples.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

pub fn decode_audio_file(path: &str, target_sr: u32) -> Result<Vec<f32>, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = std::path::Path::new(path).extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported audio format: {}", e))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "No audio track found in file".to_string())?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    let src_sr = codec_params.sample_rate.unwrap_or(44100);
    let channels = codec_params.channels.map(|c| c.count()).unwrap_or(1).max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to create decoder: {}", e))?;

    let mut mono = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else {
            continue;
        };
        if sample_buf.is_none() {
            let spec = *decoded.spec();
            let duration = decoded.capacity() as u64;
            sample_buf = Some(SampleBuffer::<f32>::new(duration, spec));
        }
        if let Some(buf) = &mut sample_buf {
            buf.copy_interleaved_ref(decoded);
            let samples = buf.samples();
            for frame in samples.chunks(channels) {
                let sum: f32 = frame.iter().sum();
                mono.push(sum / channels as f32);
            }
        }
    }

    if mono.is_empty() {
        return Err("Audio file contained no samples".to_string());
    }

    Ok(resample_linear(&mono, src_sr, target_sr))
}

fn write_wav_f32(path: &PathBuf, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| format!("Failed to create WAV: {}", e))?;
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36 + data_len;

    file.write_all(b"RIFF").map_err(|e| e.to_string())?;
    file.write_all(&file_len.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    file.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // PCM
    file.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // Mono
    file.write_all(&sample_rate.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&(sample_rate * 2).to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&2u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&16u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"data").map_err(|e| e.to_string())?;
    file.write_all(&data_len.to_le_bytes()).map_err(|e| e.to_string())?;

    for &s in samples {
        let pcm = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        file.write_all(&pcm.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn build_streams(
    input_name: &str,
    output_name: &str,
    shared: Arc<Mutex<SharedState>>,
) -> Result<Vec<Stream>, String> {
    let host = cpal::default_host();

    let input_dev = host
        .input_devices()
        .map_err(|e| format!("Failed to enumerate inputs: {}", e))?
        .find(|d| d.name().ok().as_deref() == Some(input_name))
        .ok_or_else(|| format!("Input device not found: {}", input_name))?;

    let output_dev = host
        .output_devices()
        .map_err(|e| format!("Failed to enumerate outputs: {}", e))?
        .find(|d| d.name().ok().as_deref() == Some(output_name))
        .ok_or_else(|| format!("Output device not found: {}", output_name))?;

    let in_cfg = input_dev
        .default_input_config()
        .map_err(|e| format!("Failed to get input config: {}", e))?;
    let out_cfg = output_dev
        .default_output_config()
        .map_err(|e| format!("Failed to get output config: {}", e))?;

    let in_sr = in_cfg.sample_rate().0;
    let in_ch = in_cfg.channels() as usize;
    let out_sr = out_cfg.sample_rate().0;
    let out_ch = out_cfg.channels() as usize;

    {
        let mut st = shared.lock().unwrap();
        st.output_sample_rate = out_sr;
        st.dsp.set_sample_rate(in_sr as f32);
        st.mic_ring.clear();
        st.monitor_ring.clear();
        st.routing_active = true;
        st.output_is_virtual = is_virtual_device_name(output_name);
        st.last_error = None;
    }

    let shared_in = Arc::clone(&shared);
    let err_in = Arc::clone(&shared);
    let in_stream_cfg: cpal::StreamConfig = in_cfg.clone().into();

    let process_input_mono = move |mono_samples: &[f32]| {
        let mut st = shared_in.lock().unwrap();
        let processed: Vec<f32> = mono_samples.iter().map(|&s| st.dsp.process(s)).collect();
        let resampled = if in_sr != out_sr {
            resample_linear(&processed, in_sr, out_sr)
        } else {
            processed
        };

        if st.recording {
            st.recorded_samples.extend_from_slice(&resampled);
        }

        if !st.mic_muted {
            for &s in &resampled {
                if st.mic_ring.len() > 4096 {
                    st.mic_ring.pop_front();
                }
                st.mic_ring.push_back(s);
            }
            if st.hear_voice && st.output_is_virtual {
                for &s in &resampled {
                    if st.monitor_ring.len() > 4096 {
                        st.monitor_ring.pop_front();
                    }
                    st.monitor_ring.push_back(s);
                }
            }
        }
    };

    let in_stream = match in_cfg.sample_format() {
        SampleFormat::F32 => input_dev.build_input_stream(
            &in_stream_cfg,
            move |data: &[f32], _| {
                let mut mono = Vec::with_capacity(data.len() / in_ch + 1);
                for frame in data.chunks(in_ch) {
                    let sum: f32 = frame.iter().sum();
                    mono.push(sum / in_ch as f32);
                }
                process_input_mono(&mono);
            },
            move |err| {
                let mut st = err_in.lock().unwrap();
                st.last_error = Some(err.to_string());
            },
            None,
        ),
        SampleFormat::I16 => input_dev.build_input_stream(
            &in_stream_cfg,
            move |data: &[i16], _| {
                let mut mono = Vec::with_capacity(data.len() / in_ch + 1);
                for frame in data.chunks(in_ch) {
                    let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                    mono.push(sum / in_ch as f32);
                }
                process_input_mono(&mono);
            },
            move |err| {
                let mut st = err_in.lock().unwrap();
                st.last_error = Some(err.to_string());
            },
            None,
        ),
        fmt => return Err(format!("Unsupported input sample format: {:?}", fmt)),
    }
    .map_err(|e| format!("Failed to open input stream: {}", e))?;

    let shared_out = Arc::clone(&shared);
    let err_out = Arc::clone(&shared);
    let out_stream_cfg: cpal::StreamConfig = out_cfg.clone().into();

    let fill_output_mono = move |len: usize| -> Vec<f32> {
        let mut st = shared_out.lock().unwrap();
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            let mic = st.mic_ring.pop_front().unwrap_or(0.0);
            let sb = if st.sb_playing {
                if st.sb_pos < st.sb_samples.len() {
                    let s = st.sb_samples[st.sb_pos] * st.sb_volume;
                    st.sb_pos += 1;
                    s
                } else {
                    st.sb_playing = false;
                    st.sb_samples.clear();
                    st.sb_pos = 0;
                    0.0
                }
            } else {
                0.0
            };
            out.push((mic + sb).clamp(-0.98, 0.98));
        }
        out
    };

    let out_stream = match out_cfg.sample_format() {
        SampleFormat::F32 => output_dev.build_output_stream(
            &out_stream_cfg,
            move |data: &mut [f32], _| {
                let frames = data.len() / out_ch;
                let mono = fill_output_mono(frames);
                for (i, frame) in data.chunks_mut(out_ch).enumerate() {
                    let s = mono.get(i).copied().unwrap_or(0.0);
                    for ch in frame.iter_mut() {
                        *ch = s;
                    }
                }
            },
            move |err| {
                let mut st = err_out.lock().unwrap();
                st.last_error = Some(err.to_string());
            },
            None,
        ),
        SampleFormat::I16 => output_dev.build_output_stream(
            &out_stream_cfg,
            move |data: &mut [i16], _| {
                let frames = data.len() / out_ch;
                let mono = fill_output_mono(frames);
                for (i, frame) in data.chunks_mut(out_ch).enumerate() {
                    let s = (mono.get(i).copied().unwrap_or(0.0) * 32767.0) as i16;
                    for ch in frame.iter_mut() {
                        *ch = s;
                    }
                }
            },
            move |err| {
                let mut st = err_out.lock().unwrap();
                st.last_error = Some(err.to_string());
            },
            None,
        ),
        fmt => return Err(format!("Unsupported output sample format: {:?}", fmt)),
    }
    .map_err(|e| format!("Failed to open output stream: {}", e))?;

    in_stream
        .play()
        .map_err(|e| format!("Failed to start input stream: {}", e))?;
    out_stream
        .play()
        .map_err(|e| format!("Failed to start output stream: {}", e))?;

    let mut streams = vec![in_stream, out_stream];

    // Optional local monitor stream to default speakers when routing to a virtual cable
    if is_virtual_device_name(output_name) {
        if let Some(mon_dev) = host.default_output_device() {
            if mon_dev.name().ok().as_deref() != Some(output_name) {
                if let Ok(mon_cfg) = mon_dev.default_output_config() {
                    let mon_ch = mon_cfg.channels() as usize;
                    let mon_stream_cfg: cpal::StreamConfig = mon_cfg.clone().into();
                    let shared_mon = Arc::clone(&shared);
                    let mon_stream_res = match mon_cfg.sample_format() {
                        SampleFormat::F32 => mon_dev.build_output_stream(
                            &mon_stream_cfg,
                            move |data: &mut [f32], _| {
                                let mut st = shared_mon.lock().unwrap();
                                for frame in data.chunks_mut(mon_ch) {
                                    let s = if st.hear_voice {
                                        st.monitor_ring.pop_front().unwrap_or(0.0)
                                    } else {
                                        0.0
                                    };
                                    for ch in frame.iter_mut() {
                                        *ch = s;
                                    }
                                }
                            },
                            |_| {},
                            None,
                        ),
                        SampleFormat::I16 => mon_dev.build_output_stream(
                            &mon_stream_cfg,
                            move |data: &mut [i16], _| {
                                let mut st = shared_mon.lock().unwrap();
                                for frame in data.chunks_mut(mon_ch) {
                                    let s = if st.hear_voice {
                                        (st.monitor_ring.pop_front().unwrap_or(0.0) * 32767.0) as i16
                                    } else {
                                        0
                                    };
                                    for ch in frame.iter_mut() {
                                        *ch = s;
                                    }
                                }
                            },
                            |_| {},
                            None,
                        ),
                        _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
                    };
                    if let Ok(mon_stream) = mon_stream_res {
                        if mon_stream.play().is_ok() {
                            streams.push(mon_stream);
                        }
                    }
                }
            }
        }
    }

    Ok(streams)
}

impl AudioEngine {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(SharedState {
            dsp: MicDsp::new(48000.0),
            mic_ring: VecDeque::with_capacity(4096),
            output_sample_rate: 48000,
            sb_samples: Vec::new(),
            sb_pos: 0,
            sb_playing: false,
            sb_volume: 0.8,
            mic_muted: false,
            hear_voice: false,
            monitor_ring: VecDeque::with_capacity(4096),
            recording: false,
            recorded_samples: Vec::new(),
            routing_active: false,
            output_is_virtual: false,
            last_error: None,
        }));

        let shared_thread = Arc::clone(&shared);
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCmd>();

        thread::spawn(move || {
            let mut _active_streams: Option<Vec<Stream>> = None;
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    EngineCmd::ListDevices { reply } => {
                        let _ = reply.send(enumerate_devices(&shared_thread));
                    }
                    EngineCmd::Start {
                        input_name,
                        output_name,
                        reply,
                    } => {
                        _active_streams = None;
                        match build_streams(&input_name, &output_name, Arc::clone(&shared_thread)) {
                            Ok(streams) => {
                                _active_streams = Some(streams);
                                let _ = reply.send(Ok(()));
                            }
                            Err(e) => {
                                let mut st = shared_thread.lock().unwrap();
                                st.routing_active = false;
                                let _ = reply.send(Err(e));
                            }
                        }
                    }
                    EngineCmd::Stop { reply } => {
                        _active_streams = None;
                        let mut st = shared_thread.lock().unwrap();
                        st.routing_active = false;
                        st.mic_ring.clear();
                        let _ = reply.send(());
                    }
                }
            }
        });

        Self { shared, cmd_tx }
    }

    pub fn list_devices(&self) -> AudioDevicesResponse {
        let (tx, rx) = mpsc::channel();
        if self.cmd_tx.send(EngineCmd::ListDevices { reply: tx }).is_ok() {
            if let Ok(res) = rx.recv() {
                return res;
            }
        }
        enumerate_devices(&self.shared)
    }
}

fn enumerate_devices(shared: &Arc<Mutex<SharedState>>) -> AudioDevicesResponse {
        let host = cpal::default_host();
        let default_in = host.default_input_device().and_then(|d| d.name().ok());
        let default_out = host.default_output_device().and_then(|d| d.name().ok());

        let inputs: Vec<AudioDeviceInfo> = host
            .input_devices()
            .map(|iter| {
                iter.filter_map(|d| d.name().ok())
                    .map(|name| AudioDeviceInfo {
                        is_default: default_in.as_deref() == Some(&name),
                        is_virtual: is_virtual_device_name(&name),
                        name,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut outputs: Vec<AudioDeviceInfo> = host
            .output_devices()
            .map(|iter| {
                iter.filter_map(|d| d.name().ok())
                    .map(|name| AudioDeviceInfo {
                        is_default: default_out.as_deref() == Some(&name),
                        is_virtual: is_virtual_device_name(&name),
                        name,
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Sort virtual cables first so VB-Cable Input is immediately visible
        outputs.sort_by(|a, b| b.is_virtual.cmp(&a.is_virtual).then_with(|| a.name.cmp(&b.name)));

        let has_virtual_cable = outputs.iter().any(|o| o.is_virtual);
        let (saved_in, saved_out) = load_routing_selection();

        let selected_input = saved_in
            .filter(|s| inputs.iter().any(|d| &d.name == s))
            .or(default_in)
            .or_else(|| inputs.first().map(|d| d.name.clone()));

        let selected_output = saved_out
            .filter(|s| outputs.iter().any(|d| &d.name == s))
            .or_else(|| outputs.iter().find(|d| d.is_virtual).map(|d| d.name.clone()))
            .or(default_out)
            .or_else(|| outputs.first().map(|d| d.name.clone()));

        let routing_active = shared.lock().unwrap().routing_active;

        AudioDevicesResponse {
            inputs,
            outputs,
            selected_input,
            selected_output,
            routing_active,
            has_virtual_cable,
        }
}

impl AudioEngine {
    pub fn start_routing(&self, input_name: String, output_name: String) -> Result<(), String> {
        save_routing_selection(&input_name, &output_name);
        let (tx, rx) = mpsc::channel();
        self.cmd_tx
            .send(EngineCmd::Start {
                input_name,
                output_name,
                reply: tx,
            })
            .map_err(|_| "Audio engine thread stopped".to_string())?;
        rx.recv().map_err(|_| "Audio engine failed to respond".to_string())?
    }

    pub fn stop_routing(&self) {
        let (tx, rx) = mpsc::channel();
        let _ = self.cmd_tx.send(EngineCmd::Stop { reply: tx });
        let _ = rx.recv();
    }

    pub fn update_dsp(
        &self,
        enabled: bool,
        pitch_semitones: f32,
        robot_mix: f32,
        preamp_db: f32,
        low_cut_hz: f32,
        high_cut_hz: f32,
    ) {
        let mut st = self.shared.lock().unwrap();
        st.dsp
            .update(enabled, pitch_semitones, robot_mix, preamp_db, low_cut_hz, high_cut_hz);
    }

    pub fn set_hear_voice(&self, enabled: bool) {
        let mut st = self.shared.lock().unwrap();
        st.hear_voice = enabled;
        if !enabled {
            st.monitor_ring.clear();
        }
    }

    pub fn play_soundboard(&self, file_path: &str, volume: i32) -> Result<(), String> {
        let target_sr = self.shared.lock().unwrap().output_sample_rate;
        let samples = decode_audio_file(file_path, target_sr)?;
        let mut st = self.shared.lock().unwrap();
        st.sb_samples = samples;
        st.sb_pos = 0;
        st.sb_volume = (volume.clamp(0, 100) as f32) / 100.0;
        st.sb_playing = true;
        Ok(())
    }

    pub fn set_soundboard_volume(&self, volume: i32) {
        let mut st = self.shared.lock().unwrap();
        st.sb_volume = (volume.clamp(0, 100) as f32) / 100.0;
    }

    pub fn stop_soundboard(&self) {
        let mut st = self.shared.lock().unwrap();
        st.sb_playing = false;
        st.sb_samples.clear();
        st.sb_pos = 0;
    }

    pub fn is_soundboard_playing(&self) -> bool {
        self.shared.lock().unwrap().sb_playing
    }

    pub fn is_active_output_virtual(&self) -> bool {
        let st = self.shared.lock().unwrap();
        st.routing_active && st.output_is_virtual
    }

    pub fn start_mic_test_record(&self) -> Result<(), String> {
        let mut st = self.shared.lock().unwrap();
        if !st.routing_active {
            return Err("Start audio routing first so your mic stream is active.".to_string());
        }
        st.recorded_samples.clear();
        st.recording = true;
        Ok(())
    }

    pub fn stop_mic_test_record(&self) -> Result<PathBuf, String> {
        let (samples, sr) = {
            let mut st = self.shared.lock().unwrap();
            st.recording = false;
            (std::mem::take(&mut st.recorded_samples), st.output_sample_rate)
        };
        let wav = std::env::temp_dir().join("mic_quality_test.wav");
        write_wav_f32(&wav, &samples, sr)?;
        Ok(wav)
    }
}
