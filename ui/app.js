const { invoke } = window.__TAURI__.core;

const PRESETS = {
  normal: { label: "Normal (Clean)", preamp: 0, lowCut: 20, highCut: 12000, enabled: false },
  drivethru: { label: "Drive-Thru / Phone", preamp: 4, lowCut: 400, highCut: 2200, enabled: true },
  xbox: { label: "Xbox 360 / Crunch", preamp: 22, lowCut: 450, highCut: 2000, enabled: true },
  deepfried: { label: "Deep-Fried / Blown", preamp: 38, lowCut: 500, highCut: 2800, enabled: true },
};

const state = {
  devices: [],
  selectedGuid: null,
  eqInstalled: false,
  isRecording: false,
  soundEntries: [],
  playingIndex: null,
  volume: 80,
  renameIndex: null,
};

const el = {
  tabBtnVoice: document.getElementById("tabBtnVoice"),
  tabBtnSoundboard: document.getElementById("tabBtnSoundboard"),
  panelVoice: document.getElementById("panelVoice"),
  panelSoundboard: document.getElementById("panelSoundboard"),
  deviceSelect: document.getElementById("deviceSelect"),
  hookBadge: document.getElementById("hookBadge"),
  hookNote: document.getElementById("hookNote"),
  btnRefreshDevices: document.getElementById("btnRefreshDevices"),
  btnHookMic: document.getElementById("btnHookMic"),
  activeModeBadge: document.getElementById("activeModeBadge"),
  presetBtns: Array.from(document.querySelectorAll(".preset-btn")),
  sliderPreamp: document.getElementById("sliderPreamp"),
  sliderLowCut: document.getElementById("sliderLowCut"),
  sliderHighCut: document.getElementById("sliderHighCut"),
  valPreamp: document.getElementById("valPreamp"),
  valLowCut: document.getElementById("valLowCut"),
  valHighCut: document.getElementById("valHighCut"),
  btnApplyCustom: document.getElementById("btnApplyCustom"),
  btnDisableFx: document.getElementById("btnDisableFx"),
  btnRecordTest: document.getElementById("btnRecordTest"),
  btnReplayTest: document.getElementById("btnReplayTest"),
  testStatus: document.getElementById("testStatus"),
  btnAddSounds: document.getElementById("btnAddSounds"),
  btnStopSound: document.getElementById("btnStopSound"),
  sliderSbVolume: document.getElementById("sliderSbVolume"),
  valSbVolume: document.getElementById("valSbVolume"),
  sbGrid: document.getElementById("sbGrid"),
  sbStatusText: document.getElementById("sbStatusText"),
  toast: document.getElementById("toast"),
  renameModal: document.getElementById("renameModal"),
  renameInput: document.getElementById("renameInput"),
  btnRenameCancel: document.getElementById("btnRenameCancel"),
  btnRenameSave: document.getElementById("btnRenameSave"),
};

let toastTimer = null;
function showToast(msg) {
  el.toast.textContent = msg;
  el.toast.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.toast.classList.remove("show"), 2600);
}

// Tabs
function switchTab(tab) {
  const isVoice = tab === "voice";
  el.tabBtnVoice.classList.toggle("active", isVoice);
  el.tabBtnSoundboard.classList.toggle("active", !isVoice);
  el.panelVoice.classList.toggle("active", isVoice);
  el.panelSoundboard.classList.toggle("active", !isVoice);
}

el.tabBtnVoice.addEventListener("click", () => switchTab("voice"));
el.tabBtnSoundboard.addEventListener("click", () => switchTab("soundboard"));

// Devices & Equalizer APO
function getSelectedDevice() {
  return state.devices.find((d) => d.guid === state.selectedGuid) || null;
}

function updateHookBanner() {
  if (!state.eqInstalled) {
    el.hookBadge.textContent = "APO Missing";
    el.hookBadge.className = "status-pill err";
    el.hookNote.textContent = "Equalizer APO config folder was not found.";
    return;
  }

  const dev = getSelectedDevice();
  if (!dev) {
    el.hookBadge.textContent = "No Mic";
    el.hookBadge.className = "status-pill warn";
    el.hookNote.textContent = "No active capture devices detected.";
    return;
  }

  if (dev.hooked) {
    el.hookBadge.textContent = "Hooked";
    el.hookBadge.className = "status-pill ok";
    el.hookNote.textContent = "Equalizer APO is active on this device. Changes apply live.";
  } else {
    el.hookBadge.textContent = "Not Hooked";
    el.hookBadge.className = "status-pill warn";
    el.hookNote.textContent = "Click Hook Mic, select this device under Capture devices, OK, and reboot.";
  }
}

async function refreshDevices() {
  try {
    const status = await invoke("get_eq_apo_status");
    state.eqInstalled = status.eq_apo_installed;
    state.devices = status.devices || [];
    state.selectedGuid = status.selected_guid;

    el.deviceSelect.innerHTML = "";
    if (state.devices.length === 0) {
      const opt = document.createElement("option");
      opt.textContent = "No active capture devices found";
      opt.value = "";
      el.deviceSelect.appendChild(opt);
    } else {
      for (const dev of state.devices) {
        const opt = document.createElement("option");
        opt.value = dev.guid;
        opt.textContent = dev.hooked ? `${dev.label} [Hooked]` : dev.label;
        if (dev.guid === state.selectedGuid) opt.selected = true;
        el.deviceSelect.appendChild(opt);
      }
    }
    updateHookBanner();
  } catch (err) {
    showToast(String(err));
  }
}

el.deviceSelect.addEventListener("change", async () => {
  state.selectedGuid = el.deviceSelect.value || null;
  if (state.selectedGuid) {
    await invoke("select_capture_device", { guid: state.selectedGuid });
  }
  updateHookBanner();
});

el.btnRefreshDevices.addEventListener("click", async () => {
  await refreshDevices();
  showToast("Capture devices refreshed");
});

el.btnHookMic.addEventListener("click", async () => {
  try {
    await invoke("launch_device_selector");
  } catch (err) {
    showToast(String(err));
  }
});

// Voice Changer Presets & Sliders
function syncSliderReadouts() {
  el.valPreamp.textContent = `${el.sliderPreamp.value} dB`;
  el.valLowCut.textContent = `${el.sliderLowCut.value} Hz`;
  el.valHighCut.textContent = `${el.sliderHighCut.value} Hz`;
}

function setActivePresetButton(key) {
  el.presetBtns.forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.preset === key);
  });
}

async function applyFx(modeName, preamp, lowCut, highCut, enabled, presetKey = null) {
  const dev = getSelectedDevice();
  const deviceLine = dev ? dev.device_line : "";
  if (enabled && !deviceLine) {
    showToast("Select a capture device first");
    return;
  }

  el.sliderPreamp.value = preamp;
  el.sliderLowCut.value = lowCut;
  el.sliderHighCut.value = highCut;
  syncSliderReadouts();
  setActivePresetButton(presetKey);

  try {
    await invoke("apply_mic_fx", {
      deviceLine,
      modeName,
      preampDb: Number(preamp),
      lowCutHz: Number(lowCut),
      highCutHz: Number(highCut),
      enabled,
    });
    el.activeModeBadge.textContent = `Active: ${modeName}`;
  } catch (err) {
    showToast(String(err));
  }
}

el.presetBtns.forEach((btn) => {
  btn.addEventListener("click", () => {
    const key = btn.dataset.preset;
    const p = PRESETS[key];
    if (!p) return;
    applyFx(p.label, p.preamp, p.lowCut, p.highCut, p.enabled, key);
  });
});

[el.sliderPreamp, el.sliderLowCut, el.sliderHighCut].forEach((s) => {
  s.addEventListener("input", syncSliderReadouts);
});

el.btnApplyCustom.addEventListener("click", () => {
  applyFx(
    "Custom EQ",
    el.sliderPreamp.value,
    el.sliderLowCut.value,
    el.sliderHighCut.value,
    true,
    null
  );
});

el.btnDisableFx.addEventListener("click", () => {
  applyFx("Disabled", 0, 20, 12000, false, "normal");
});

// Mic Test
el.btnRecordTest.addEventListener("click", async () => {
  if (!state.isRecording) {
    try {
      await invoke("start_mic_record");
      state.isRecording = true;
      el.btnRecordTest.classList.remove("btn-secondary");
      el.btnRecordTest.classList.add("btn-danger", "recording");
      el.btnRecordTest.querySelector("span").textContent = "Stop & Play Back";
      el.testStatus.textContent = "Recording...";
    } catch (err) {
      showToast(String(err));
    }
  } else {
    try {
      await invoke("stop_mic_record", { playAfter: true });
      state.isRecording = false;
      el.btnRecordTest.classList.add("btn-secondary");
      el.btnRecordTest.classList.remove("btn-danger", "recording");
      el.btnRecordTest.querySelector("span").textContent = "Record Mic Test";
      el.btnReplayTest.disabled = false;
      el.testStatus.textContent = "Playing back test";
    } catch (err) {
      state.isRecording = false;
      showToast(String(err));
    }
  }
});

el.btnReplayTest.addEventListener("click", async () => {
  try {
    await invoke("replay_mic_test");
    el.testStatus.textContent = "Playing back test";
  } catch (err) {
    showToast(String(err));
  }
});

// Soundboard
function updateStopButton() {
  el.btnStopSound.disabled = state.playingIndex === null;
  if (state.playingIndex !== null && state.soundEntries[state.playingIndex]) {
    el.sbStatusText.textContent = `Playing: ${state.soundEntries[state.playingIndex].name} (click to stop)`;
  } else {
    el.sbStatusText.textContent = "Click a clip to play, click again to stop";
  }
}

function renderSoundboard() {
  el.sbGrid.innerHTML = "";
  if (state.soundEntries.length === 0) {
    const empty = document.createElement("div");
    empty.className = "sb-empty";
    empty.textContent = "No clips added yet. Click Add MP3 / Audio to load multiple files.";
    el.sbGrid.appendChild(empty);
    updateStopButton();
    return;
  }

  state.soundEntries.forEach((entry, index) => {
    const isPlaying = state.playingIndex === index;
    const pad = document.createElement("div");
    pad.className = `sb-pad${isPlaying ? " playing" : ""}`;
    pad.title = entry.file_path;

    const top = document.createElement("div");
    top.className = "sb-pad-top";

    const stateLabel = document.createElement("span");
    stateLabel.className = "sb-pad-state";
    stateLabel.textContent = isPlaying ? "Playing (Click to Stop)" : "Ready";

    const actions = document.createElement("div");
    actions.className = "sb-pad-actions";

    const renameBtn = document.createElement("button");
    renameBtn.className = "sb-mini-btn";
    renameBtn.title = "Rename";
    renameBtn.innerHTML = `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/></svg>`;
    renameBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      openRenameModal(index);
    });

    const removeBtn = document.createElement("button");
    removeBtn.className = "sb-mini-btn remove";
    removeBtn.title = "Remove";
    removeBtn.innerHTML = `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`;
    removeBtn.addEventListener("click", async (e) => {
      e.stopPropagation();
      if (state.playingIndex === index) {
        await stopSound();
      } else if (state.playingIndex !== null && state.playingIndex > index) {
        state.playingIndex -= 1;
      }
      state.soundEntries.splice(index, 1);
      await invoke("save_soundboard", { entries: state.soundEntries });
      renderSoundboard();
    });

    actions.appendChild(renameBtn);
    actions.appendChild(removeBtn);
    top.appendChild(stateLabel);
    top.appendChild(actions);

    const nameEl = document.createElement("div");
    nameEl.className = "sb-pad-name";
    nameEl.textContent = entry.name;

    pad.appendChild(top);
    pad.appendChild(nameEl);

    pad.addEventListener("click", async () => {
      if (state.playingIndex === index) {
        await stopSound();
        return;
      }
      try {
        await invoke("play_soundboard_clip", {
          filePath: entry.file_path,
          volume: state.volume,
        });
        state.playingIndex = index;
        renderSoundboard();
      } catch (err) {
        showToast(String(err));
      }
    });

    el.sbGrid.appendChild(pad);
  });

  updateStopButton();
}

async function stopSound() {
  await invoke("stop_soundboard");
  state.playingIndex = null;
  renderSoundboard();
}

el.btnStopSound.addEventListener("click", stopSound);

el.btnAddSounds.addEventListener("click", async () => {
  try {
    const picked = await invoke("pick_audio_files");
    if (!picked || picked.length === 0) return;
    state.soundEntries.push(...picked);
    await invoke("save_soundboard", { entries: state.soundEntries });
    renderSoundboard();
    showToast(`Added ${picked.length} clip${picked.length > 1 ? "s" : ""}`);
  } catch (err) {
    showToast(String(err));
  }
});

el.sliderSbVolume.addEventListener("input", async () => {
  state.volume = Number(el.sliderSbVolume.value);
  el.valSbVolume.textContent = `${state.volume}%`;
  await invoke("set_soundboard_volume", { volume: state.volume });
});

// Rename Modal
function openRenameModal(index) {
  state.renameIndex = index;
  el.renameInput.value = state.soundEntries[index].name;
  el.renameModal.classList.remove("hidden");
  el.renameInput.focus();
  el.renameInput.select();
}

function closeRenameModal() {
  state.renameIndex = null;
  el.renameModal.classList.add("hidden");
}

async function saveRename() {
  if (state.renameIndex === null) return;
  const val = el.renameInput.value.trim();
  if (val) {
    state.soundEntries[state.renameIndex].name = val;
    await invoke("save_soundboard", { entries: state.soundEntries });
    renderSoundboard();
  }
  closeRenameModal();
}

el.btnRenameCancel.addEventListener("click", closeRenameModal);
el.btnRenameSave.addEventListener("click", saveRename);
el.renameInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") saveRename();
  if (e.key === "Escape") closeRenameModal();
});

// Poll playback status so finished clips clear their playing highlight
setInterval(async () => {
  if (state.playingIndex === null) return;
  try {
    const playing = await invoke("is_soundboard_playing");
    if (!playing) {
      state.playingIndex = null;
      renderSoundboard();
    }
  } catch {
    // ignore transient poll errors
  }
}, 400);

// Init
async function init() {
  await refreshDevices();
  const hasTest = await invoke("has_mic_test");
  el.btnReplayTest.disabled = !hasTest;

  const sb = await invoke("load_soundboard");
  state.soundEntries = sb.entries || [];
  state.volume = sb.volume ?? 80;
  el.sliderSbVolume.value = state.volume;
  el.valSbVolume.textContent = `${state.volume}%`;
  renderSoundboard();
}

init();
