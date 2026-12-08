use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundEntry {
    pub name: String,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundboardState {
    pub entries: Vec<SoundEntry>,
    pub volume: i32,
}

fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("MicQualityChanger")
}

fn config_file() -> PathBuf {
    data_dir().join("soundboard.txt")
}

fn volume_file() -> PathBuf {
    data_dir().join("volume.txt")
}

pub fn load_state() -> SoundboardState {
    let mut entries = Vec::new();
    if let Ok(content) = fs::read_to_string(config_file()) {
        for line in content.lines() {
            if let Some((name, path)) = line.split_once('|') {
                let path = path.trim();
                if !path.is_empty() {
                    entries.push(SoundEntry {
                        name: name.trim().to_string(),
                        file_path: path.to_string(),
                    });
                }
            }
        }
    }

    let volume = fs::read_to_string(volume_file())
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .map(|v| v.clamp(0, 100))
        .unwrap_or(80);

    SoundboardState { entries, volume }
}

pub fn save_entries(entries: &[SoundEntry]) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create data dir: {}", e))?;
    let mut lines = Vec::with_capacity(entries.len());
    for entry in entries {
        lines.push(format!("{}|{}", entry.name.replace('|', "-"), entry.file_path));
    }
    fs::write(config_file(), lines.join("\r\n"))
        .map_err(|e| format!("Failed to save soundboard: {}", e))
}

pub fn save_volume(volume: i32) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(volume_file(), volume.clamp(0, 100).to_string());
}

pub fn pick_audio_files() -> Vec<SoundEntry> {
    let Some(files) = rfd::FileDialog::new()
        .set_title("Add MP3 / Audio Clips to Soundboard")
        .add_filter("Audio Files", &["mp3", "wav", "m4a", "wma"])
        .pick_files()
    else {
        return Vec::new();
    };

    files
        .into_iter()
        .map(|path| {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Clip")
                .to_string();
            SoundEntry {
                name,
                file_path: path.to_string_lossy().to_string(),
            }
        })
        .collect()
}
