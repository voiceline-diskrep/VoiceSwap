use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureDevice {
    pub guid: String,
    pub label: String,
    pub device_line: String,
    pub hooked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqApoStatus {
    pub eq_apo_installed: bool,
    pub config_dir: String,
    pub devices: Vec<CaptureDevice>,
    pub selected_guid: Option<String>,
}

fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("MicQualityChanger")
}

fn selected_device_file() -> PathBuf {
    app_data_dir().join("selected_device.txt")
}

pub fn save_selected_guid(guid: &str) {
    let dir = app_data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(selected_device_file(), guid.trim());
}

pub fn load_selected_guid() -> Option<String> {
    fs::read_to_string(selected_device_file())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn get_eq_apo_config_dir() -> PathBuf {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey(r"SOFTWARE\EqualizerAPO") {
        if let Ok(config_path) = key.get_value::<String, _>("ConfigPath") {
            let p = PathBuf::from(config_path.trim());
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(r"C:\Program Files\EqualizerAPO\config")
}

fn get_eq_apo_root_dir() -> PathBuf {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey(r"SOFTWARE\EqualizerAPO") {
        if let Ok(install_path) = key.get_value::<String, _>("InstallPath") {
            let p = PathBuf::from(install_path.trim());
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(r"C:\Program Files\EqualizerAPO")
}

fn is_device_hooked(guid: &str) -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // Check Equalizer APO 1.4.x Child APOs registry key
    let child_apo_path = format!(r"SOFTWARE\EqualizerAPO\Child APOs\{}", guid);
    if hklm.open_subkey(&child_apo_path).is_ok() {
        return true;
    }

    // Check MMDevices FxProperties (,1 PreMix or ,5 StreamEffect)
    let fx_path = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture\{}\FxProperties",
        guid
    );
    if let Ok(fx_key) = hklm.open_subkey(&fx_path) {
        if fx_key
            .get_raw_value("{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5")
            .is_ok()
            || fx_key
                .get_raw_value("{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1")
                .is_ok()
        {
            return true;
        }
    }

    false
}

pub fn list_capture_devices() -> Vec<CaptureDevice> {
    let mut devices = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(capture_root) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture") else {
        return devices;
    };

    for guid_res in capture_root.enum_keys() {
        let Ok(guid) = guid_res else { continue };
        let Ok(dev_key) = capture_root.open_subkey(&guid) else { continue };
        let state: u32 = dev_key.get_value("DeviceState").unwrap_or(0);
        if state != 1 {
            continue;
        }

        let mut desc = String::new();
        let mut name = String::new();
        if let Ok(props) = dev_key.open_subkey("Properties") {
            desc = props
                .get_value::<String, _>("{a45c254e-df1c-4efd-8020-67d146a850e0},2")
                .unwrap_or_default();
            name = props
                .get_value::<String, _>("{b3f8fa53-0004-438e-9003-51a46e139bfc},6")
                .unwrap_or_default();
        }

        let display = match (desc.trim().is_empty(), name.trim().is_empty()) {
            (false, false) => format!("{} ({})", name.trim(), desc.trim()),
            (false, true) => desc.trim().to_string(),
            (true, false) => name.trim().to_string(),
            (true, true) => guid.clone(),
        };

        let eq_name = match (desc.trim().is_empty(), name.trim().is_empty()) {
            (false, false) => format!("{} {}", desc.trim(), name.trim()),
            (false, true) => desc.trim().to_string(),
            (true, false) => name.trim().to_string(),
            (true, true) => guid.clone(),
        };

        let device_line = format!("Device: {} {}", eq_name, guid);
        let hooked = is_device_hooked(&guid);

        devices.push(CaptureDevice {
            guid,
            label: display,
            device_line,
            hooked,
        });
    }

    // Sort hooked devices first, then alphabetically
    devices.sort_by(|a, b| b.hooked.cmp(&a.hooked).then_with(|| a.label.cmp(&b.label)));
    devices
}

pub fn get_status() -> EqApoStatus {
    let config_dir = get_eq_apo_config_dir();
    let eq_apo_installed = config_dir.exists();
    let devices = list_capture_devices();

    let saved = load_selected_guid();
    let selected_guid = saved
        .filter(|g| devices.iter().any(|d| &d.guid == g))
        .or_else(|| devices.first().map(|d| d.guid.clone()));

    EqApoStatus {
        eq_apo_installed,
        config_dir: config_dir.to_string_lossy().to_string(),
        devices,
        selected_guid,
    }
}

pub fn ensure_include_line(config_dir: &Path) -> Result<(), String> {
    if !config_dir.exists() {
        return Err(format!(
            "Equalizer APO config folder not found at {}",
            config_dir.display()
        ));
    }

    let mic_fx_path = config_dir.join("mic_fx.txt");
    if !mic_fx_path.exists() {
        fs::write(&mic_fx_path, "# Mic Quality Changer\r\n")
            .map_err(|e| format!("Failed to create mic_fx.txt: {}", e))?;
    }

    let main_config_path = config_dir.join("config.txt");
    if main_config_path.exists() {
        let existing = fs::read_to_string(&main_config_path)
            .map_err(|e| format!("Failed to read config.txt: {}", e))?;
        let has_active_include = existing.lines().any(|line| {
            let trimmed = line.trim();
            !trimmed.starts_with('#') && trimmed.eq_ignore_ascii_case("Include: mic_fx.txt")
        });
        if !has_active_include {
            let sep = if existing.is_empty() || existing.ends_with('\n') {
                ""
            } else {
                "\r\n"
            };
            let updated = format!("{}{}Include: mic_fx.txt\r\n", existing, sep);
            fs::write(&main_config_path, updated)
                .map_err(|e| format!("Failed to update config.txt: {}", e))?;
        }
    } else {
        fs::write(&main_config_path, "Include: mic_fx.txt\r\n")
            .map_err(|e| format!("Failed to write config.txt: {}", e))?;
    }

    Ok(())
}

pub fn apply_mic_fx(
    device_line: &str,
    mode_name: &str,
    preamp_db: i32,
    low_cut_hz: i32,
    high_cut_hz: i32,
    enabled: bool,
) -> Result<(), String> {
    let config_dir = get_eq_apo_config_dir();
    ensure_include_line(&config_dir)?;

    let mic_fx_path = config_dir.join("mic_fx.txt");
    let content = if !enabled {
        format!("# Mic Quality Changer: {}\r\n", mode_name)
    } else {
        format!(
            "# Mic Quality Changer: {}\r\n{}\r\nPreamp: {} dB\r\nFilter: ON HP Fc {} Hz\r\nFilter: ON LP Fc {} Hz\r\n",
            mode_name, device_line, preamp_db, low_cut_hz, high_cut_hz
        )
    };

    fs::write(&mic_fx_path, content).map_err(|e| format!("Failed to write mic_fx.txt: {}", e))
}

pub fn launch_device_selector() -> Result<(), String> {
    let root = get_eq_apo_root_dir();
    let selector = root.join("DeviceSelector.exe");
    let legacy = root.join("Configurator.exe");
    let target = if selector.exists() {
        selector
    } else if legacy.exists() {
        legacy
    } else {
        return Err(format!(
            "Equalizer APO DeviceSelector.exe was not found in {}",
            root.display()
        ));
    };

    Command::new(&target)
        .current_dir(target.parent().unwrap_or(&root))
        .spawn()
        .map_err(|e| format!("Could not launch DeviceSelector: {}", e))?;

    Ok(())
}
