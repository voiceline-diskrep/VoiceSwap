# 🚀 Project Handover & Continuity Dossier

> **Source Device:** Windows PC (`C:\Users\russell`)  
> **Target Device:** New Windows PC / Destination Machine  
> **Handover Date & Time:** 2026-12-08 17:55  
> **Project Root:** `C:\Users\russell\.gemini\antigravity\scratch\mic-quality-changer`  
> **Archive Package:** `HANDOVER_ARCHIVE.zip` (placed in project root)  
> **Compiled Deliverable:** `C:\Users\russell\Desktop\Mic Quality Changer.exe` (`v1.1.0`, 25,600 bytes)

---

## 1. 🎯 Executive Summary & Purpose
- **What this project does:** **Mic Quality Changer** (`v1.1.0`) is a lightweight, zero-dependency Windows desktop utility (single-file C# WinForms compiled via `csc.exe`) that lets the user degrade/distort their microphone quality in real time using **Equalizer APO** (`Preamp` + High-Pass/Low-Pass filters), record & play back live mic tests, and trigger `.mp3`/`.wav` clips from a built-in **Soundboard (MP3)** tab.
- **Core Value Proposition / Goal:** Provide a fast, dark-mode, one-click tool on the Desktop to switch between clean audio and lo-fi/crushed mic presets (Drive-Thru, Xbox 360, Deep-Fried, or custom sliders), preview how it sounds locally, and play soundboard clips without touching existing Peace headphone/speaker EQ settings.
- **Current Lifecycle Stage:** Active MVP (`v1.1.0`) — core mic FX, mic test playback, and MP3 soundboard work on the source machine; needs multi-device GUID detection and Equalizer APO 1.4.x registry-key fixes for seamless portability to a new PC.

---

## 2. 👤 User Preferences & Working Style
- **Developer Habits & Daily Flow:**
  - Prefers **single-file, zero-dependency** compilation directly to `C:\Users\russell\Desktop\Mic Quality Changer.exe` using the built-in 64-bit .NET Framework 4 compiler (`csc.exe`) — no `.csproj`, `.sln`, or NuGet packages.
  - Tracks patch versions in `version.txt` (`1.1.0`) and `MainForm.Text` (`"Mic Quality Changer v1.1.0"`).
  - Tests changes immediately via the GUI (`Record Mic Test` → `Stop & Play Back`) and live Equalizer APO config reloads (`mic_fx.txt`).
- **Styling & Engineering Preferences:**
  - Dark-mode WinForms UI (`BackColor = RGB(24, 24, 28)`, panels `RGB(32, 32, 38)` / `RGB(36, 36, 42)`, accent blue `RGB(65, 110, 220)`, `FlatStyle.Flat` borderless buttons, `Segoe UI` 9.5f).
  - Fixed-size, uncluttered window (`460x566`, `FormBorderStyle.FixedSingle`, `MaximizeBox = false`) with a two-tab layout (`Mic Quality` | `Soundboard (MP3)`).
- **Tooling & Environment Setup:**
  - Compiler: `C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe`
  - Audio Engine: **Equalizer APO** (v1.4.2 at `C:\Program Files\EqualizerAPO`), coexisting with **Peace** (`Include: peace.txt` in `config.txt`).
  - No Git repository or CrowBrain setup is initialized yet for this project.

---

## 3. 📈 Current Progress & Architecture Breakdown
- **Completed Features & Working Components:**
  - [x] **Mic Quality Tab (`BuildMicTab`):**
    - 4 quick presets: `Normal (Clean)`, `Drive-Thru / Phone` (`4 dB`, `400–2200 Hz`), `Xbox 360 / Crunch` (`22 dB`, `450–2000 Hz`), and `Deep-Fried / Blown` (`38 dB`, `500–2800 Hz`).
    - 3 custom sliders: `Distortion (Preamp)` (`0–45 dB`), `Low-Cut` (`20–1000 Hz`), `High-Cut` (`800–12000 Hz`) + `Apply Custom` button.
    - `Disable FX` button: stops active WAV test playback, resets sliders, and clears `mic_fx.txt`.
    - Non-destructive `EnsureIncludeLine()`: appends `Include: mic_fx.txt` to `C:\Program Files\EqualizerAPO\config\config.txt` without altering `Include: peace.txt`.
    - `Hook Mic` button: launches `DeviceSelector.exe` (fallback `Configurator.exe`) with `WorkingDirectory = Path.GetDirectoryName(exePath)` so Qt6 platform plugins load cleanly.
  - [x] **Live Mic Test Loop (`ToggleRecordTest`, `PlayTestWav`):**
    - Records via `winmm.dll!mciSendStringA` (`waveaudio` alias `mic_test`), saves to `%TEMP%\mic_quality_test.wav`, and plays back via `System.Media.SoundPlayer` (`Replay Last Test` button).
  - [x] **Soundboard (MP3) Tab (`BuildSoundboardTab`):**
    - Multi-select `+ Add MP3 / WAV` (`*.mp3;*.wav;*.m4a;*.wma`), `Stop Sound` button, `0–100%` volume slider (`setaudio sb_clip volume to 0..1000`), scrollable pad grid, and right-click context menu (`Rename` / `Remove`).
    - Persists clips in `%APPDATA%\MicQualityChanger\soundboard.txt` (`Name|AbsoluteFilePath`).
- **In-Progress / Device-Specific Gaps:**
  - [ ] Dynamic capture device selector (currently hardcoded to `Microphone picun G2` GUID).
  - [ ] Direct soundboard routing into Discord/voice chat (requires **VB-Cable** + Windows Volume Mixer routing, or an in-app WASAPI/WaveOut device selector).
- **High-Level Architecture Map:**
  - `MicQualityChanger.cs` (839 lines): `SoundEntry` DTO + `MainForm` (UI, tab switching, Equalizer APO config/registry controller, MCI mic recorder + `SoundPlayer`, MCI `mpegvideo` soundboard).
  - `version.txt`: Plaintext version string (`1.1.0`).
  - `HANDOVER_ARCHIVE.zip`: Source archive for transfer.
  - External runtime files:
    - `C:\Program Files\EqualizerAPO\config\config.txt` (`Include: peace.txt`, `Include: mic_fx.txt`)
    - `C:\Program Files\EqualizerAPO\config\mic_fx.txt`
    - `%APPDATA%\MicQualityChanger\soundboard.txt`
    - `%TEMP%\mic_quality_test.wav`

---

## 4. 🐛 Current Bugs, Blockers & Known Issues
- **Active Bugs & Blockers:**
  1. **Hardcoded Microphone Name & GUID (Transfer Blocker):**
     - **Location:** `MicQualityChanger.cs:27-28`, `623`, `631`
     - **Details:** `MicDeviceLine` and `MicRegPath` hardcode `Microphone picun G2 {eee678f9-d037-45a8-81e5-0c970d74d3c1}`, and `EqApoConfigDir` is hardcoded to `C:\Program Files\EqualizerAPO\config`.
     - **Impact on New Device:** On a new PC (or a different USB port/microphone), Windows assigns a different MMDevice GUID, so Equalizer APO will silently ignore `mic_fx.txt` until updated.
  2. **`RefreshHookStatus()` False Negative on Equalizer APO 1.4.2:**
     - **Location:** `MicQualityChanger.cs:614-633`
     - **Details:** `RefreshHookStatus()` only checks legacy registry value `{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1` (`PKEY_FX_PreMixEffectClsid`). Equalizer APO 1.4.2 on Windows 10/11 writes `{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5` (`PKEY_FX_StreamEffectClsid`) and registers under `HKLM\SOFTWARE\EqualizerAPO\Child APOs\<GUID>`.
     - **Impact:** Even when the mic is properly hooked and working, the top status banner stays yellow (`"First-time setup..."`). It also only runs once at startup.
  3. **Missing Equalizer APO Error Handling:**
     - **Location:** `MicQualityChanger.cs:729-756, 814-829`
     - **Details:** `EnsureIncludeLine()` silently returns if `C:\Program Files\EqualizerAPO\config` doesn't exist, causing a `DirectoryNotFoundException` popup when clicking any preset.
  4. **Soundboard VB-Cable Routing Conflict:**
     - **Location:** `MicQualityChanger.cs:377, 545, 716`
     - **Details:** Both Soundboard playback and `Replay Last Test` share the same process/default output. Routing `Mic Quality Changer.exe` to `CABLE Input` in Windows Volume Mixer also routes mic test replays into `CABLE Input`.
- **Minor / Polish Issues:**
  - `mciSendStringA` (`CharSet.Ansi`) can break non-ASCII file paths (`mciSendStringW` + `CharSet.Unicode` recommended).
  - `tbSbVolume` resets to `80%` on restart (not saved in `soundboard.txt`).
  - `btnReplayTest` starts disabled even if `%TEMP%\mic_quality_test.wav` exists from a prior session.
  - `EnsureIncludeLine()` uses `IndexOf("Include: mic_fx.txt")` which would match a commented line (`# Include: mic_fx.txt`).
- **Environmental & OS Nuances:**
  - **Windows-only:** Relies on WinForms, `winmm.dll` MCI, `HKLM\...\MMDevices\Audio\Capture`, and Equalizer APO.
  - **Permissions:** Equalizer APO grants `BUILTIN\Users` FullControl on `config\`, so normal runs don't need Admin; only `DeviceSelector.exe` requires UAC elevation (plus a reboot) the first time you hook a mic.
  - **Missing Secrets or Keys:** None (no API keys or `.env` files).

---

## 5. 🛠️ Quickstart on New Device
1. **Install Equalizer APO (~45s):**
   - Download and install **Equalizer APO** (v1.4.x) to `C:\Program Files\EqualizerAPO`.
2. **Extract Archive (~10s):**
   ```powershell
   Expand-Archive -Path HANDOVER_ARCHIVE.zip -DestinationPath "C:\Users\$env:USERNAME\.gemini\antigravity\scratch\mic-quality-changer"
   ```
3. **Update Microphone GUID for the New PC (~30s):**
   Run this in PowerShell to list your active capture devices and their GUIDs:
   ```powershell
   Get-ChildItem "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture" | ForEach-Object {
     $state = (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DeviceState
     if ($state -eq 1) {
       $p = Get-ItemProperty (Join-Path $_.PSPath "Properties") -ErrorAction SilentlyContinue
       [PSCustomObject]@{ Guid = $_.PSChildName; Desc = $p.'{a45c254e-df1c-4efd-8020-67d146a850e0},2'; Name = $p.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6' }
     }
   } | Format-Table -AutoSize
   ```
   Update `MicDeviceLine` and `MicRegPath` in `MicQualityChanger.cs` (lines 27–28) with the new device's name and GUID.
4. **Build Directly to Desktop (~5s):**
   ```powershell
   C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /target:winexe /optimize+ /out:"$env:USERPROFILE\Desktop\Mic Quality Changer.exe" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll /reference:System.dll "C:\Users\$env:USERNAME\.gemini\antigravity\scratch\mic-quality-changer\MicQualityChanger.cs"
   ```
5. **Hook the Mic & Verify (~30s + reboot):**
   - Open `Mic Quality Changer.exe` from Desktop → click **Hook Mic** → **Capture devices** tab → check your microphone → **OK** → **reboot once**.
   - After reboot, select **Xbox 360 / Crunch**, click **Record Mic Test**, speak, and click **Stop & Play Back** to verify.
   - *(Optional)* Install **VB-Cable** (`https://vb-audio.com/Cable/`) if you want to route the **Soundboard (MP3)** tab into Discord via Windows Volume Mixer.

---

## 6. 📝 Immediate Next Steps / Roadmap
- **Top Priority Task 1:** Fix `RefreshHookStatus()` to check `,5` (`PKEY_FX_StreamEffectClsid`) and `HKLM\SOFTWARE\EqualizerAPO\Child APOs\<GUID>` in addition to `,1`, and add a refresh button/check after `DeviceSelector.exe` exits.
- **Top Priority Task 2:** Replace the hardcoded `Microphone picun G2` GUID with a dynamic **Capture Device Dropdown** (reading `HKLM\...\MMDevices\Audio\Capture` where `DeviceState == 1`) so the `.exe` works on any PC or mic without recompiling.
- **Backlog / Enhancements:**
  - Read `ConfigPath` from `HKLM\SOFTWARE\EqualizerAPO` instead of hardcoding `C:\Program Files\EqualizerAPO\config`.
  - Switch `mciSendStringA` to `mciSendStringW` (`CharSet.Unicode`) and persist soundboard volume in `soundboard.txt`.
  - Add a dedicated output device selector for the Soundboard tab (e.g., via WaveOut/WASAPI) so soundboard clips can target `CABLE Input` independently of `Replay Last Test`.
