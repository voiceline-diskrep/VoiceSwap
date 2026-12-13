#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod dsp;
mod engine;
mod soundboard;

use engine::{AudioDevicesResponse, AudioEngine};
use soundboard::{SoundEntry, SoundboardState};
use std::process::Command;
use tauri::State;

#[tauri::command]
fn get_audio_devices(engine: State<'_, AudioEngine>) -> AudioDevicesResponse {
    engine.list_devices()
}

#[tauri::command]
fn start_routing(
    engine: State<'_, AudioEngine>,
    input_name: String,
    output_name: String,
) -> Result<(), String> {
    engine.start_routing(input_name, output_name)
}

#[tauri::command]
fn stop_routing(engine: State<'_, AudioEngine>) {
    engine.stop_routing();
}

#[tauri::command]
fn apply_mic_fx(
    engine: State<'_, AudioEngine>,
    pitch_semitones: f32,
    robot_mix: f32,
    preamp_db: f32,
    low_cut_hz: f32,
    high_cut_hz: f32,
    enabled: bool,
) {
    if !enabled {
        audio::stop_mic_playback();
    }
    engine.update_dsp(
        enabled,
        pitch_semitones,
        robot_mix,
        preamp_db,
        low_cut_hz,
        high_cut_hz,
    );
}

#[tauri::command]
fn set_hear_voice(engine: State<'_, AudioEngine>, enabled: bool) {
    engine.set_hear_voice(enabled);
}

#[tauri::command]
fn open_vbcable_page() -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", "https://vb-audio.com/Cable/"])
        .spawn()
        .map_err(|e| format!("Failed to open browser: {}", e))?;
    Ok(())
}

#[tauri::command]
fn has_mic_test() -> bool {
    audio::has_mic_test()
}

#[tauri::command]
fn start_mic_record(engine: State<'_, AudioEngine>) -> Result<(), String> {
    audio::stop_mic_playback();
    engine.start_mic_test_record()
}

#[tauri::command]
fn stop_mic_record(engine: State<'_, AudioEngine>, play_after: bool) -> Result<(), String> {
    engine.stop_mic_test_record()?;
    if play_after {
        audio::replay_mic_test()?;
    }
    Ok(())
}

#[tauri::command]
fn replay_mic_test() -> Result<(), String> {
    audio::replay_mic_test()
}

#[tauri::command]
fn load_soundboard() -> SoundboardState {
    soundboard::load_state()
}

#[tauri::command]
fn save_soundboard(entries: Vec<SoundEntry>) -> Result<(), String> {
    soundboard::save_entries(&entries)
}

#[tauri::command]
fn pick_audio_files() -> Vec<SoundEntry> {
    soundboard::pick_audio_files()
}

#[tauri::command]
fn play_soundboard_clip(
    engine: State<'_, AudioEngine>,
    file_path: String,
    volume: i32,
    hear_locally: bool,
) -> Result<(), String> {
    engine.play_soundboard(&file_path, volume)?;
    if hear_locally && engine.is_active_output_virtual() {
        let _ = audio::play_soundboard_clip(&file_path, volume);
    }
    Ok(())
}

#[tauri::command]
fn set_soundboard_volume(engine: State<'_, AudioEngine>, volume: i32) {
    soundboard::save_volume(volume);
    engine.set_soundboard_volume(volume);
    audio::set_soundboard_volume(volume);
}

#[tauri::command]
fn set_hear_soundboard(enabled: bool) {
    soundboard::save_hear_locally(enabled);
    if !enabled {
        audio::stop_soundboard();
    }
}

#[tauri::command]
fn stop_soundboard(engine: State<'_, AudioEngine>) {
    engine.stop_soundboard();
    audio::stop_soundboard();
}

#[tauri::command]
fn is_soundboard_playing(engine: State<'_, AudioEngine>) -> bool {
    engine.is_soundboard_playing()
}

fn main() {
    let engine = AudioEngine::new();

    tauri::Builder::default()
        .manage(engine)
        .invoke_handler(tauri::generate_handler![
            get_audio_devices,
            start_routing,
            stop_routing,
            apply_mic_fx,
            set_hear_voice,
            open_vbcable_page,
            has_mic_test,
            start_mic_record,
            stop_mic_record,
            replay_mic_test,
            load_soundboard,
            save_soundboard,
            pick_audio_files,
            play_soundboard_clip,
            set_soundboard_volume,
            set_hear_soundboard,
            stop_soundboard,
            is_soundboard_playing,
        ])
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                audio::cleanup_all();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running VoiceSwap");
}
