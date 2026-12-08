#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod eq_apo;
mod soundboard;

use eq_apo::EqApoStatus;
use soundboard::{SoundEntry, SoundboardState};

#[tauri::command]
fn get_eq_apo_status() -> EqApoStatus {
    eq_apo::get_status()
}

#[tauri::command]
fn select_capture_device(guid: String) {
    eq_apo::save_selected_guid(&guid);
}

#[tauri::command]
fn apply_mic_fx(
    device_line: String,
    mode_name: String,
    preamp_db: i32,
    low_cut_hz: i32,
    high_cut_hz: i32,
    enabled: bool,
) -> Result<(), String> {
    if !enabled {
        audio::stop_mic_playback();
    }
    eq_apo::apply_mic_fx(
        &device_line,
        &mode_name,
        preamp_db,
        low_cut_hz,
        high_cut_hz,
        enabled,
    )
}

#[tauri::command]
fn launch_device_selector() -> Result<(), String> {
    eq_apo::launch_device_selector()
}

#[tauri::command]
fn has_mic_test() -> bool {
    audio::has_mic_test()
}

#[tauri::command]
fn start_mic_record() -> Result<(), String> {
    audio::start_mic_record()
}

#[tauri::command]
fn stop_mic_record(play_after: bool) -> Result<(), String> {
    audio::stop_mic_record(play_after)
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
fn play_soundboard_clip(file_path: String, volume: i32) -> Result<(), String> {
    audio::play_soundboard_clip(&file_path, volume)
}

#[tauri::command]
fn set_soundboard_volume(volume: i32) {
    soundboard::save_volume(volume);
    audio::set_soundboard_volume(volume);
}

#[tauri::command]
fn stop_soundboard() {
    audio::stop_soundboard();
}

#[tauri::command]
fn is_soundboard_playing() -> bool {
    audio::is_soundboard_playing()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_eq_apo_status,
            select_capture_device,
            apply_mic_fx,
            launch_device_selector,
            has_mic_test,
            start_mic_record,
            stop_mic_record,
            replay_mic_test,
            load_soundboard,
            save_soundboard,
            pick_audio_files,
            play_soundboard_clip,
            set_soundboard_volume,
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
