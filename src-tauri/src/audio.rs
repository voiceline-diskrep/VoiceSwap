use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static IS_RECORDING: AtomicBool = AtomicBool::new(false);

#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(
        lpszCommand: *const u16,
        lpszReturnString: *mut u16,
        cchReturn: u32,
        hwndCallback: isize,
    ) -> u32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn mci_send(cmd: &str) -> Result<String, u32> {
    let wide_cmd = to_wide(cmd);
    let mut buf = [0u16; 256];
    let err = unsafe { mciSendStringW(wide_cmd.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, 0) };
    if err != 0 {
        return Err(err);
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Ok(String::from_utf16_lossy(&buf[..len]))
}

pub fn test_wav_path() -> PathBuf {
    std::env::temp_dir().join("mic_quality_test.wav")
}

pub fn has_mic_test() -> bool {
    test_wav_path().exists()
}

pub fn start_mic_record() -> Result<(), String> {
    stop_mic_playback();
    let _ = mci_send("close mic_test");
    if let Err(err) = mci_send("open new Type waveaudio Alias mic_test") {
        return Err(format!("Could not open microphone for recording (MCI error {}).", err));
    }
    if let Err(err) = mci_send("record mic_test") {
        let _ = mci_send("close mic_test");
        return Err(format!("Could not start recording (MCI error {}).", err));
    }
    IS_RECORDING.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn stop_mic_record(play_after: bool) -> Result<(), String> {
    if IS_RECORDING.swap(false, Ordering::SeqCst) {
        let _ = mci_send("stop mic_test");
        let wav = test_wav_path();
        if wav.exists() {
            let _ = fs::remove_file(&wav);
        }
        let save_cmd = format!("save mic_test \"{}\"", wav.to_string_lossy());
        let _ = mci_send(&save_cmd);
        let _ = mci_send("close mic_test");
    }
    if play_after {
        replay_mic_test()?;
    }
    Ok(())
}

pub fn replay_mic_test() -> Result<(), String> {
    let wav = test_wav_path();
    if !wav.exists() {
        return Err("No test recording found yet.".to_string());
    }
    stop_mic_playback();
    let open_cmd = format!("open \"{}\" type waveaudio alias mic_playback", wav.to_string_lossy());
    if let Err(err) = mci_send(&open_cmd) {
        return Err(format!("Could not open test recording (MCI error {}).", err));
    }
    if let Err(err) = mci_send("play mic_playback from 0") {
        let _ = mci_send("close mic_playback");
        return Err(format!("Playback failed (MCI error {}).", err));
    }
    Ok(())
}

pub fn stop_mic_playback() {
    let _ = mci_send("stop mic_playback");
    let _ = mci_send("close mic_playback");
}

pub fn play_soundboard_clip(file_path: &str, volume_percent: i32) -> Result<(), String> {
    let path = PathBuf::from(file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }
    stop_soundboard();
    let open_cmd = format!("open \"{}\" type mpegvideo alias sb_clip", file_path);
    if let Err(err) = mci_send(&open_cmd) {
        return Err(format!("Could not open audio file (MCI error {}).", err));
    }
    set_soundboard_volume(volume_percent);
    if let Err(err) = mci_send("play sb_clip from 0") {
        let _ = mci_send("close sb_clip");
        return Err(format!("Playback failed (MCI error {}).", err));
    }
    Ok(())
}

pub fn set_soundboard_volume(volume_percent: i32) {
    let clamped = volume_percent.clamp(0, 100);
    let vol = clamped * 10;
    let _ = mci_send(&format!("setaudio sb_clip volume to {}", vol));
}

pub fn stop_soundboard() {
    let _ = mci_send("stop sb_clip");
    let _ = mci_send("close sb_clip");
}

pub fn is_soundboard_playing() -> bool {
    match mci_send("status sb_clip mode") {
        Ok(mode) => mode.trim().eq_ignore_ascii_case("playing"),
        Err(_) => false,
    }
}

pub fn cleanup_all() {
    let _ = stop_mic_record(false);
    stop_mic_playback();
    stop_soundboard();
}
