# VoiceSwap

A lightweight Windows desktop voice changer and soundboard built with **Rust (Tauri v2)** and **Vanilla HTML/CSS/JS**.

## Features

- **Voice Changer (Equalizer APO):**
  - Uses your existing Windows capture devices and Equalizer APO setup (`config.txt` / `mic_fx.txt`) without creating a new virtual mic or altering existing headphone/speaker EQ (`peace.txt`).
  - Dynamic capture device detection with Equalizer APO 1.4.x hook status verification.
  - Presets: `Normal (Clean)`, `Drive-Thru / Phone`, `Xbox 360 / Crunch`, `Deep-Fried / Blown`.
  - Custom parameters: `Distortion (Preamp)`, `Low-Cut`, `High-Cut`, `Apply Custom`, `Disable FX`.
  - Built-in local mic test recording and playback.
- **Soundboard (MP3 / Audio):**
  - Multi-select file picker to add multiple MP3/WAV/M4A/WMA clips at once.
  - Click a pad to play, and click again (or use **Stop Sound**) to stop playback.
  - Persistent volume slider, rename, and remove controls.

## Build (Windows)

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\voiceswap-target"
cd src-tauri
cargo build --release
```
