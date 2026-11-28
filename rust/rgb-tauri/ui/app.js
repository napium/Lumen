const { invoke, Channel } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const EFFECTS = [
  { id: "system", label: "System (CPU / GPU / RAM / Wasser)", color: false, speed: false },
  { id: "static", label: "Statisch", color: true, speed: false },
  { id: "gradient", label: "Farbverlauf / Welle", color: true, speed: true },
  { id: "breathe", label: "Atmen (Pulsieren)", color: true, speed: true },
  { id: "rainbow", label: "Regenbogen", color: false, speed: true },
  { id: "comet", label: "Komet", color: true, speed: true },
  { id: "fire", label: "Feuer", color: false, speed: true },
  { id: "aurora", label: "Aurora", color: false, speed: true },
  { id: "tetris", label: "Tetris (RAM)", color: false, speed: true },
  { id: "temp", label: "Hardware-Temperatur (Wasser)", color: false, speed: false },
  { id: "cpu", label: "CPU-Auslastung", color: false, speed: false },
  { id: "gpu", label: "GPU-Auslastung", color: false, speed: false },
  { id: "ram", label: "RAM-Pegel", color: false, speed: false },
  { id: "audio", label: "Audio-Visualizer", color: false, speed: false },
  { id: "off", label: "Aus", color: false, speed: false },
];

const HW_MODES = [
  { id: "static", label: "Statisch", color: true, speed: false },
  { id: "pulse", label: "Pulsieren (Atmen)", color: true, speed: true },
  { id: "cycle", label: "Farbzyklus / Regenbogen", color: false, speed: true },
  { id: "off", label: "Aus", color: false, speed: false },
];

const HW_DEVICES = [
  { hw_id: "board", label: "Mainboard (IT5702)", note: "Flash-Speicher (Boot & Offline)", supportsAnim: true },
  { hw_id: "gpu", label: "GPU (RX 7800 XT)", note: "Flash-Speicher (Boot & Offline)", supportsAnim: true },
  { hw_id: "fans", label: "Lüfter (Lighting Node CORE, 6×)", note: "Controller-Speicher (Boot & Offline)", supportsAnim: true },
  { hw_id: "ram", label: "RAM (4× Vengeance RGB Pro)", note: "Controller-Speicher (Boot & Offline)", supportsAnim: true },
  { hw_id: "aio", label: "Pumpenkopf (H150i)", note: "Statisch / Aus beim Beenden", supportsAnim: false },
  { hw_id: "pad", label: "Controller (DualSense)", note: "Statisch / Aus bis getrennt", supportsAnim: false },
];

let devices = [];
let store = null;
let latestPreview = null;
let hwApplyStatus = null; // { ok: boolean, text: string } | null

// Auswahlzustand: { kind: "global" } | { kind: "hardware" } | { kind: "group", name } | { kind: "device", id } | { kind: "leds", id, indices: Set }
let scope = { kind: "global" };
let interactionMode = "move"; // "move" | "select"

// Canvas-Geometrie & Interaktion
const canvas = document.getElementById("preview-canvas");
const ctx = canvas.getContext("2d");
const wrap = document.getElementById("canvas-wrap");
let deviceRects = []; // { id, x, y, w, h, leds: [{ idx, cx, cy, r }] }
let dragState = null; // { type: "card"|"marquee", ... }

function activeProfile() {
  return store.profiles.find((p) => p.name === store.active_profile) || store.profiles[0];
}

function deviceConfig(id) {
  const p = activeProfile();
  return p.devices[id] || { enabled: true, brightness: 255, group: "", override_effect: null, led_overrides: {}, canvas_pos: null };
}

function getBoxSize(dev) {
  if (dev.id === "fans_rear") return [102, 108];
  if (dev.id === "fans_top") return [184, 104];
  if (dev.id === "fans_front") return [104, 242];
  if (dev.id === "ram") return [124, 148];
  if (dev.id === "aio") return [116, 118];
  if (dev.id === "gpu") return [210, 74];
  if (dev.id === "macropad") return [156, 114];
  return [136, 74];
}

function getCanvasPos(dev) {
  const cfg = deviceConfig(dev.id);
  return cfg.canvas_pos || dev.default_canvas_pos;
}

// --- UI Rendering ---

function renderHeader() {
  const sel = document.getElementById("profile-select");
  sel.innerHTML = "";
  for (const p of store.profiles) {
    const opt = document.createElement("option");
    opt.value = p.name;
    opt.textContent = p.name;
    if (p.name === store.active_profile) opt.selected = true;
    sel.appendChild(opt);
  }
  document.getElementById("chk-auto-audio").checked = activeProfile().auto_audio;
}

function renderSidebarLeft() {
  const prof = activeProfile();
  document.getElementById("btn-global-scope").classList.toggle("active", scope.kind === "global");
  document.getElementById("btn-hardware-scope").classList.toggle("active", scope.kind === "hardware");

  const groupList = document.getElementById("group-list");
  groupList.innerHTML = "";
  const groupNames = Object.keys(prof.groups);
  if (groupNames.length === 0) {
    const empty = document.createElement("div");
    empty.style.color = "var(--dim)";
    empty.style.fontSize = "11.5px";
    empty.textContent = "Keine Gruppen angelegt";
    groupList.appendChild(empty);
  } else {
    for (const gname of groupNames) {
      const card = document.createElement("div");
      card.className = "group-card" + (scope.kind === "group" && scope.name === gname ? " selected" : "");
      const members = devices.filter((d) => (prof.devices[d.id]?.group || "") === gname).length;
      card.innerHTML = `<span>${gname}</span><span style="color:var(--dim);font-size:11px">${members} Geräte</span>`;
      card.onclick = () => {
        scope = { kind: "group", name: gname };
        renderAll();
      };
      groupList.appendChild(card);
    }
  }

  const devList = document.getElementById("device-list");
  devList.innerHTML = "";
  for (const dev of devices) {
    const cfg = deviceConfig(dev.id);
    const isSel = (scope.kind === "device" || scope.kind === "leds") && scope.id === dev.id;
    const card = document.createElement("div");
    card.className = "dev-card" + (isSel ? " selected" : "");

    const row = document.createElement("div");
    row.className = "dev-row";
    const title = document.createElement("div");
    title.className = "dev-title";
    title.innerHTML = `<span class="status-dot ${dev.connected ? "online" : ""}"></span><span>${dev.label}</span>`;

    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.checked = cfg.enabled;
    toggle.title = "Gerät an/aus";
    toggle.onclick = (e) => e.stopPropagation();
    toggle.onchange = async () => {
      store = await invoke("set_device_settings", { deviceId: dev.id, enabled: toggle.checked });
      renderSidebarLeft();
    };
    row.append(title, toggle);

    const meta = document.createElement("div");
    meta.className = "dev-meta";
    const statusTxt = dev.connected ? "Verbunden" : "Getrennt";
    const grpLabel = cfg.group ? `Gruppe: ${cfg.group}` : cfg.override_effect ? "Eigener Effekt" : "Global";
    meta.innerHTML = `<span>${statusTxt} · ${dev.led_count} LEDs</span><span>${grpLabel}</span>`;

    const ctrl = document.createElement("div");
    ctrl.className = "dev-controls";
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = 0;
    slider.max = 255;
    slider.value = cfg.brightness;
    slider.onclick = (e) => e.stopPropagation();
    const valLbl = document.createElement("span");
    valLbl.style.fontSize = "11px";
    valLbl.style.color = "var(--muted)";
    valLbl.style.width = "32px";
    valLbl.style.textAlign = "right";
    valLbl.textContent = `${Math.round((cfg.brightness / 255) * 100)}%`;
    slider.oninput = () => {
      valLbl.textContent = `${Math.round((slider.value / 255) * 100)}%`;
      invoke("set_device_settings", { deviceId: dev.id, brightness: Number(slider.value) }).then((s) => (store = s));
    };
    ctrl.append(slider, valLbl);

    card.append(row, meta, ctrl);
    card.onclick = () => {
      scope = { kind: "device", id: dev.id };
      renderAll();
    };
    devList.appendChild(card);
  }
}

function buildHardwareEditor(cfg, swatches, supportsAnim, onChange) {
  const wrapEl = document.createElement("div");
  wrapEl.style.display = "flex";
  wrapEl.style.flexDirection = "column";
  wrapEl.style.gap = "10px";

  const modes = supportsAnim ? HW_MODES : HW_MODES.filter((m) => m.id === "static" || m.id === "off");
  const curMode = modes.find((m) => m.id === cfg.mode) || modes[0];

  const modeField = document.createElement("div");
  modeField.className = "field";
  modeField.innerHTML = `<label><span>Modus</span></label>`;
  const modeSel = document.createElement("select");
  for (const m of modes) {
    const opt = document.createElement("option");
    opt.value = m.id;
    opt.textContent = m.label;
    if (m.id === curMode.id) opt.selected = true;
    modeSel.appendChild(opt);
  }
  modeSel.onchange = async () => {
    cfg.mode = modeSel.value;
    await onChange({ ...cfg });
    renderInspector();
  };
  modeField.appendChild(modeSel);
  wrapEl.appendChild(modeField);

  if (curMode.color) {
    wrapEl.appendChild(
      buildColorField(cfg.color || "006EFF", swatches, async (hex) => {
        cfg.color = hex;
        await onChange({ ...cfg });
      })
    );
  }

  if (curMode.speed) {
    const spdField = document.createElement("div");
    spdField.className = "field";
    spdField.innerHTML = `<label><span>Geschwindigkeit</span></label>`;
    const spdSel = document.createElement("select");
    for (const [val, lbl] of [[0, "Langsam"], [1, "Mittel"], [2, "Schnell"]]) {
      const opt = document.createElement("option");
      opt.value = String(val);
      opt.textContent = lbl;
      if (Number(cfg.speed) === val) opt.selected = true;
      spdSel.appendChild(opt);
    }
    spdSel.onchange = async () => {
      cfg.speed = Number(spdSel.value);
      await onChange({ ...cfg });
    };
    spdField.appendChild(spdSel);
    wrapEl.appendChild(spdField);
  }

  if (curMode.id !== "off") {
    wrapEl.appendChild(
      buildSlider("Helligkeit", cfg.brightness, 0, 255, 1, (v) => `${Math.round((v / 255) * 100)}%`, async (v) => {
        cfg.brightness = Math.round(v);
        await onChange({ ...cfg });
      })
    );
  }

  return wrapEl;
}

function renderHardwareInspector(title, body, prof) {
  title.textContent = "Inspector · Ohne Programm (Offline)";
  const hw = structuredClone(store.hardware || {
    apply_on_exit: true,
    global: { mode: "static", color: "006EFF", speed: 1, brightness: 120 },
    overrides: {},
  });

  const saveHw = async (nextHw) => {
    store = await invoke("set_hardware_settings", { hardware: nextHw });
  };

  const hint = document.createElement("div");
  hint.className = "hint-box";
  hint.textContent =
    "Diese Beleuchtung wird angezeigt, wenn SpectraSync nicht läuft (beim Booten, ohne App-Start oder nach dem Beenden). Mainboard, GPU, Lüfter und RAM speichern direkt im Controller.";
  body.appendChild(hint);

  const exitToggle = document.createElement("label");
  exitToggle.className = "toggle-chip";
  const exitChk = document.createElement("input");
  exitChk.type = "checkbox";
  exitChk.checked = hw.apply_on_exit;
  exitChk.onchange = async () => {
    hw.apply_on_exit = exitChk.checked;
    await saveHw(hw);
  };
  exitToggle.append(exitChk, document.createTextNode("Beim Beenden aktivieren (weiterleuchten)"));
  body.appendChild(exitToggle);

  const globalTitle = document.createElement("div");
  globalTitle.className = "section-head";
  globalTitle.textContent = "Globale Offline-Beleuchtung";
  body.appendChild(globalTitle);

  body.appendChild(
    buildHardwareEditor({ ...hw.global }, prof.swatches, true, async (nextGlobal) => {
      hw.global = nextGlobal;
      await saveHw(hw);
    })
  );

  const btnSave = document.createElement("button");
  btnSave.className = "btn btn-primary";
  btnSave.textContent = "Jetzt auf Hardware speichern";
  btnSave.onclick = async () => {
    btnSave.disabled = true;
    btnSave.textContent = "Speichere auf Hardware…";
    try {
      const report = await invoke("apply_hardware_now");
      const results = report.results || [];
      const okCount = results.filter((r) => r.ok).length;
      const fails = results.filter((r) => !r.ok);
      if (results.length === 0) {
        hwApplyStatus = { ok: false, text: "Keine verbundenen Geräte gefunden." };
      } else if (fails.length === 0) {
        hwApplyStatus = { ok: true, text: `Auf ${okCount} Gerät(en) gespeichert. Aktiv beim Booten und nach dem Beenden.` };
      } else {
        const detail = fails.map((f) => `${f.hw_id}: ${f.error || "Fehler"}`).join("; ");
        hwApplyStatus = { ok: false, text: `${okCount}/${results.length} gespeichert · Fehler: ${detail}` };
      }
    } catch (err) {
      hwApplyStatus = { ok: false, text: String(err) };
    } finally {
      renderInspector();
    }
  };
  body.appendChild(btnSave);

  if (hwApplyStatus) {
    const msg = document.createElement("div");
    msg.className = "hw-status-msg " + (hwApplyStatus.ok ? "ok" : "err");
    msg.textContent = hwApplyStatus.text;
    body.appendChild(msg);
  }

  const ovHead = document.createElement("div");
  ovHead.className = "section-head";
  ovHead.style.borderTop = "1px solid var(--border)";
  ovHead.style.paddingTop = "10px";
  ovHead.textContent = "Geräte-Ausnahmen (optional)";
  body.appendChild(ovHead);

  for (const devInfo of HW_DEVICES) {
    const isConnected = devices.some((d) => d.hw_id === devInfo.hw_id && d.connected);
    const hasOv = Object.prototype.hasOwnProperty.call(hw.overrides, devInfo.hw_id);

    const card = document.createElement("div");
    card.className = "hw-override-card";

    const head = document.createElement("div");
    head.className = "hw-override-head";

    const titleWrap = document.createElement("div");
    titleWrap.className = "hw-override-title";
    titleWrap.innerHTML =
      `<div class="dev-title"><span class="status-dot ${isConnected ? "online" : ""}"></span><span>${devInfo.label}</span></div>` +
      `<span class="hw-override-note">${devInfo.note}</span>`;

    const chkLbl = document.createElement("label");
    chkLbl.className = "toggle-chip";
    chkLbl.style.padding = "2px 7px";
    chkLbl.style.fontSize = "11px";
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = hasOv;
    chk.onchange = async () => {
      if (chk.checked) {
        const base = { ...hw.global };
        if (!devInfo.supportsAnim && base.mode !== "off") base.mode = "static";
        hw.overrides[devInfo.hw_id] = base;
      } else {
        delete hw.overrides[devInfo.hw_id];
      }
      await saveHw(hw);
      renderInspector();
    };
    chkLbl.append(chk, document.createTextNode("Eigene"));
    head.append(titleWrap, chkLbl);
    card.appendChild(head);

    if (hasOv) {
      card.appendChild(
        buildHardwareEditor({ ...hw.overrides[devInfo.hw_id] }, prof.swatches, devInfo.supportsAnim, async (nextOv) => {
          hw.overrides[devInfo.hw_id] = nextOv;
          await saveHw(hw);
        })
      );
    }

    body.appendChild(card);
  }
}

function renderInspector() {
  const title = document.getElementById("inspector-title");
  const body = document.getElementById("inspector-body");
  body.innerHTML = "";
  const prof = activeProfile();

  if (scope.kind === "hardware") {
    renderHardwareInspector(title, body, prof);
    return;
  }

  if (scope.kind === "leds") {
    const dev = devices.find((d) => d.id === scope.id);
    const indices = Array.from(scope.indices).sort((a, b) => a - b);
    title.textContent = `Inspector · ${indices.length} LEDs`;

    const info = document.createElement("div");
    info.className = "hint-box";
    info.textContent = `Ausgewählt auf ${dev.label}: LED ${indices.slice(0, 8).join(", ")}${indices.length > 8 ? " …" : ""}`;
    body.appendChild(info);

    let currentHex = "00E5FF";
    const dcfg = deviceConfig(dev.id);
    if (indices.length > 0 && dcfg.led_overrides[indices[0]]) {
      currentHex = dcfg.led_overrides[indices[0]];
    }

    body.appendChild(
      buildColorField(currentHex, prof.swatches, async (hex) => {
        store = await invoke("set_led_colors", { deviceId: dev.id, indices, color: hex });
      })
    );

    const btnReset = document.createElement("button");
    btnReset.className = "btn";
    btnReset.textContent = "Ausgewählte LEDs zurück auf Effekt";
    btnReset.onclick = async () => {
      store = await invoke("set_led_colors", { deviceId: dev.id, indices, color: null });
    };
    body.appendChild(btnReset);

    const btnClear = document.createElement("button");
    btnClear.className = "btn btn-ghost";
    btnClear.textContent = "Auswahl aufheben";
    btnClear.onclick = () => {
      scope = { kind: "device", id: dev.id };
      renderAll();
    };
    body.appendChild(btnClear);
    return;
  }

  let eff;
  let onSaveEffect;

  if (scope.kind === "global") {
    title.textContent = "Inspector · Global";
    eff = { ...prof.global };
    onSaveEffect = async (next) => {
      store = await invoke("set_global_effect", { effect: next });
    };
  } else if (scope.kind === "group") {
    title.textContent = `Inspector · Gruppe "${scope.name}"`;
    eff = { ...(prof.groups[scope.name] || prof.global) };
    onSaveEffect = async (next) => {
      store = await invoke("set_group_effect", { group: scope.name, effect: next });
    };
  } else {
    const dev = devices.find((d) => d.id === scope.id);
    const dcfg = deviceConfig(dev.id);
    title.textContent = `Inspector · ${dev.label}`;

    // Gruppe zuweisen
    const grpField = document.createElement("div");
    grpField.className = "field";
    grpField.innerHTML = `<label><span>Gruppe / Zone</span></label>`;
    const grpSel = document.createElement("select");
    const optNone = document.createElement("option");
    optNone.value = "";
    optNone.textContent = "Keine (Global)";
    grpSel.appendChild(optNone);
    for (const g of Object.keys(prof.groups)) {
      const opt = document.createElement("option");
      opt.value = g;
      opt.textContent = g;
      if (dcfg.group === g) opt.selected = true;
      grpSel.appendChild(opt);
    }
    grpSel.onchange = async () => {
      store = await invoke("set_device_settings", { deviceId: dev.id, group: grpSel.value });
      renderSidebarLeft();
    };
    grpField.appendChild(grpSel);
    body.appendChild(grpField);

    // Override Toggle
    const ovToggle = document.createElement("label");
    ovToggle.className = "toggle-chip";
    const ovChk = document.createElement("input");
    ovChk.type = "checkbox";
    ovChk.checked = dcfg.override_effect !== null;
    ovChk.onchange = async () => {
      const ov = ovChk.checked ? { ...prof.global } : null;
      store = await invoke("set_device_settings", { deviceId: dev.id, overrideEffect: ov });
      renderAll();
    };
    ovToggle.append(ovChk, document.createTextNode("Eigener Geräte-Effekt (Override)"));
    body.appendChild(ovToggle);

    const ovKeys = Object.keys(dcfg.led_overrides || {});
    if (ovKeys.length > 0) {
      const clearLeds = document.createElement("button");
      clearLeds.className = "btn btn-sm";
      clearLeds.textContent = `${ovKeys.length} Per-LED-Overrides löschen`;
      clearLeds.onclick = async () => {
        store = await invoke("clear_all_led_overrides", { deviceId: dev.id });
        renderInspector();
      };
      body.appendChild(clearLeds);
    }

    if (!dcfg.override_effect) {
      const hint = document.createElement("div");
      hint.className = "hint-box";
      hint.textContent = dcfg.group
        ? `Erbt Effekt von Gruppe "${dcfg.group}". Aktiviere den Override für gerätespezifische Effekte.`
        : "Erbt Effekt von Global. Aktiviere den Override für gerätespezifische Effekte.";
      body.appendChild(hint);
      return;
    }

    eff = { ...dcfg.override_effect };
    onSaveEffect = async (next) => {
      store = await invoke("set_device_settings", { deviceId: dev.id, overrideEffect: next });
    };
  }

  // Effekt-Auswahl
  const effMeta = EFFECTS.find((e) => e.id === eff.effect) || EFFECTS[0];
  const effField = document.createElement("div");
  effField.className = "field";
  effField.innerHTML = `<label><span>Effekt</span></label>`;
  const effSel = document.createElement("select");
  for (const e of EFFECTS) {
    const opt = document.createElement("option");
    opt.value = e.id;
    opt.textContent = e.label;
    if (e.id === eff.effect) opt.selected = true;
    effSel.appendChild(opt);
  }
  effSel.onchange = async () => {
    eff.effect = effSel.value;
    await onSaveEffect(eff);
    renderInspector();
  };
  effField.appendChild(effSel);
  body.appendChild(effField);

  if (effMeta.color) {
    body.appendChild(
      buildColorField(eff.color || "00E5FF", prof.swatches, async (hex) => {
        eff.color = hex;
        await onSaveEffect(eff);
      })
    );
  }

  if (effMeta.speed) {
    body.appendChild(
      buildSlider("Geschwindigkeit", eff.speed, 0.05, 1.5, 0.05, (v) => `${v.toFixed(2)}×`, async (v) => {
        eff.speed = v;
        await onSaveEffect(eff);
      })
    );
  }

  // Richtung
  const dirField = document.createElement("div");
  dirField.className = "field";
  dirField.innerHTML = `<label><span>Richtung</span></label>`;
  const dirSel = document.createElement("select");
  for (const [val, lbl] of [["forward", "Links -> Rechts"], ["backward", "Rechts -> Links"], ["vertical", "Vertikal (Unten -> Oben)"]]) {
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = lbl;
    if (eff.direction === val) opt.selected = true;
    dirSel.appendChild(opt);
  }
  dirSel.onchange = async () => {
    eff.direction = dirSel.value;
    await onSaveEffect(eff);
  };
  dirField.appendChild(dirSel);
  body.appendChild(dirField);

  // Helligkeit
  body.appendChild(
    buildSlider("Helligkeit", eff.brightness, 0, 255, 1, (v) => `${Math.round((v / 255) * 100)}%`, async (v) => {
      eff.brightness = Math.round(v);
      await onSaveEffect(eff);
    })
  );

  // Auto-Audio Details im Global-Scope
  if (scope.kind === "global") {
    const sep = document.createElement("div");
    sep.style.borderTop = "1px solid var(--border)";
    sep.style.paddingTop = "10px";
    sep.className = "field";
    sep.innerHTML = `<label><span>Audio-Erkennung (Prozess)</span></label>`;
    const playerInp = document.createElement("input");
    playerInp.className = "input";
    playerInp.value = prof.player;
    playerInp.onchange = async () => {
      store = await invoke("set_audio_settings", {
        autoAudio: activeProfile().auto_audio,
        player: playerInp.value,
        stopDelay: activeProfile().stop_delay,
      });
    };
    sep.appendChild(playerInp);
    sep.appendChild(
      buildSlider("Audio-Nachlauf", prof.stop_delay, 1, 30, 1, (v) => `${Math.round(v)} s`, async (v) => {
        store = await invoke("set_audio_settings", {
          autoAudio: activeProfile().auto_audio,
          player: activeProfile().player,
          stopDelay: Math.round(v),
        });
      })
    );
    body.appendChild(sep);
  }
}

function buildColorField(initialHex, swatches, onChange) {
  const hexClean = (initialHex || "00E5FF").replace("#", "").toUpperCase();
  const wrapEl = document.createElement("div");
  wrapEl.className = "field";
  wrapEl.innerHTML = `<label><span>Farbe</span><button class="btn btn-xs" id="add-sw">+ Merken</button></label>`;

  const row = document.createElement("div");
  row.className = "color-row";
  const picker = document.createElement("input");
  picker.type = "color";
  picker.value = "#" + hexClean;
  const txt = document.createElement("input");
  txt.className = "input";
  txt.maxLength = 7;
  txt.value = "#" + hexClean;

  let tmr = null;
  const emit = (val) => {
    const clean = val.replace("#", "").toUpperCase();
    if (!/^[0-9A-F]{6}$/.test(clean)) return;
    picker.value = "#" + clean;
    txt.value = "#" + clean;
    clearTimeout(tmr);
    tmr = setTimeout(() => onChange(clean), 40);
  };

  picker.oninput = () => emit(picker.value);
  txt.onchange = () => emit(txt.value);
  row.append(picker, txt);
  wrapEl.appendChild(row);

  const swGrid = document.createElement("div");
  swGrid.className = "swatches";
  for (const sw of swatches) {
    const b = document.createElement("div");
    b.className = "swatch" + (sw.toUpperCase() === hexClean ? " active" : "");
    b.style.background = "#" + sw;
    b.title = "#" + sw;
    b.onclick = () => emit(sw);
    swGrid.appendChild(b);
  }
  wrapEl.appendChild(swGrid);

  wrapEl.querySelector("#add-sw").onclick = async () => {
    const cur = picker.value.replace("#", "").toUpperCase();
    const list = [cur, ...swatches.filter((s) => s !== cur)].slice(0, 8);
    store = await invoke("set_swatches", { swatches: list });
    renderInspector();
  };

  return wrapEl;
}

function buildSlider(label, value, min, max, step, fmt, onCommit) {
  const el = document.createElement("div");
  el.className = "field";
  const lbl = document.createElement("label");
  const valSpan = document.createElement("span");
  valSpan.textContent = fmt(value);
  lbl.innerHTML = `<span>${label}</span>`;
  lbl.appendChild(valSpan);

  const rng = document.createElement("input");
  rng.type = "range";
  rng.min = min;
  rng.max = max;
  rng.step = step;
  rng.value = value;
  let tmr = null;
  rng.oninput = () => {
    const v = Number(rng.value);
    valSpan.textContent = fmt(v);
    clearTimeout(tmr);
    tmr = setTimeout(() => onCommit(v), 50);
  };

  el.append(lbl, rng);
  return el;
}

function renderAll() {
  if (!store) return;
  renderHeader();
  renderSidebarLeft();
  renderInspector();
}

// --- HTML5 Canvas Live-Vorschau ---

function resizeCanvas() {
  const rect = wrap.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.max(1, Math.floor(rect.width * dpr));
  canvas.height = Math.max(1, Math.floor(rect.height * dpr));
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

function drawCanvas() {
  const W = wrap.clientWidth;
  const H = wrap.clientHeight;
  ctx.clearRect(0, 0, W, H);

  // Dezentes Punkt-Raster
  ctx.fillStyle = "#1d2027";
  for (let gx = 24; gx < W; gx += 28) {
    for (let gy = 24; gy < H; gy += 28) {
      ctx.fillRect(gx, gy, 1.5, 1.5);
    }
  }

  if (!store || devices.length === 0) {
    requestAnimationFrame(drawCanvas);
    return;
  }

  // Offset-Mapping in das flache RGB-Array (nach eindeutigem slot_index)
  const slotOffsets = [];
  const slotSizes = [];
  for (const dev of devices) {
    if (dev.slot_index !== null && dev.slot_index !== undefined) {
      const need = (dev.led_offset + dev.led_count) * 3;
      slotSizes[dev.slot_index] = Math.max(slotSizes[dev.slot_index] || 0, need);
    }
  }
  let off = 0;
  for (let s = 0; s < slotSizes.length; s++) {
    slotOffsets[s] = off;
    off += slotSizes[s] || 0;
  }

  const rgbBuf = latestPreview ? latestPreview.rgb : null;
  const prof = activeProfile();
  deviceRects = [];

  for (const dev of devices) {
    const [bw, bh] = getBoxSize(dev);
    const pos = getCanvasPos(dev);
    const bx = Math.round(Math.max(12, Math.min(W - bw - 12, pos[0] * W - bw / 2)));
    const by = Math.round(Math.max(12, Math.min(H - bh - 12, pos[1] * H - bh / 2)));
    const isSel = (scope.kind === "device" || scope.kind === "leds") && scope.id === dev.id;

    // Karte
    ctx.fillStyle = "#1a1c20";
    ctx.strokeStyle = isSel ? "#7d8597" : "#262930";
    ctx.lineWidth = isSel ? 1.5 : 1;
    roundRect(ctx, bx, by, bw, bh, 8);
    ctx.fill();
    ctx.stroke();

    // Kopfzeile
    ctx.fillStyle = dev.connected ? "#d5dae4" : "#676e7b";
    ctx.font = "600 11.5px 'Segoe UI', sans-serif";
    ctx.fillText(dev.label, bx + 10, by + 18);
    if (!dev.connected) {
      ctx.fillStyle = "#676e7b";
      ctx.font = "10px 'Segoe UI', sans-serif";
      ctx.fillText("Getrennt", bx + 10, by + bh - 8);
    }

    const padTop = 26;
    const areaW = bw - 20;
    const areaH = bh - padTop - 10;
    const leds = [];
    const baseOff = dev.slot_index !== null && dev.slot_index !== undefined
      ? slotOffsets[dev.slot_index] + dev.led_offset * 3
      : -1;
    const ledOv = prof.devices[dev.id]?.led_overrides || {};

    for (let i = 0; i < dev.local_leds.length; i++) {
      const [lx, ly] = dev.local_leds[i];
      const cx = bx + 10 + lx * areaW;
      const cy = by + padTop + ly * areaH;
      const radius = dev.led_count === 1 ? 10 : dev.led_count <= 8 ? 7.5 : 4.6;

      let r = 38, g = 42, b = 50;
      if (dev.connected && rgbBuf && baseOff >= 0 && baseOff + i * 3 + 2 < rgbBuf.length) {
        r = rgbBuf[baseOff + i * 3];
        g = rgbBuf[baseOff + i * 3 + 1];
        b = rgbBuf[baseOff + i * 3 + 2];
      }

      const lum = r + g + b;
      ctx.save();
      if (lum > 18) {
        ctx.shadowColor = `rgb(${r},${g},${b})`;
        ctx.shadowBlur = dev.led_count === 1 ? 18 : 11;
      }
      ctx.fillStyle = lum > 8 ? `rgb(${r},${g},${b})` : "#262930";
      ctx.beginPath();
      ctx.arc(cx, cy, radius, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();

      // Markierung für Auswahl oder statischen LED-Override
      const ledSelected = scope.kind === "leds" && scope.id === dev.id && scope.indices.has(i);
      if (ledSelected) {
        ctx.strokeStyle = "#ffffff";
        ctx.lineWidth = 1.8;
        ctx.beginPath();
        ctx.arc(cx, cy, radius + 2.5, 0, Math.PI * 2);
        ctx.stroke();
      } else if (ledOv[i]) {
        ctx.strokeStyle = "#9ca3af";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.arc(cx, cy, radius + 1.5, 0, Math.PI * 2);
        ctx.stroke();
      }

      leds.push({ idx: i, cx, cy, r: radius + 4 });
    }

    deviceRects.push({ id: dev.id, x: bx, y: by, w: bw, h: bh, leds });
  }

  // Auswahlrechteck
  if (dragState && dragState.type === "marquee") {
    const x = Math.min(dragState.x0, dragState.x1);
    const y = Math.min(dragState.y0, dragState.y1);
    const w = Math.abs(dragState.x1 - dragState.x0);
    const h = Math.abs(dragState.y1 - dragState.y0);
    ctx.fillStyle = "rgba(255, 255, 255, 0.06)";
    ctx.strokeStyle = "rgba(236, 239, 244, 0.7)";
    ctx.lineWidth = 1;
    ctx.fillRect(x, y, w, h);
    ctx.strokeRect(x, y, w, h);
  }

  requestAnimationFrame(drawCanvas);
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + w - r, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + r);
  ctx.lineTo(x + w, y + h - r);
  ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
  ctx.lineTo(x + r, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - r);
  ctx.lineTo(x, y + r);
  ctx.quadraticCurveTo(x, y, x + r, y);
  ctx.closePath();
}

function canvasCoords(e) {
  const r = canvas.getBoundingClientRect();
  return [e.clientX - r.left, e.clientY - r.top];
}

canvas.addEventListener("mousedown", (e) => {
  const [mx, my] = canvasCoords(e);

  // Erst prüfen, ob eine konkrete LED geklickt wurde
  for (let di = deviceRects.length - 1; di >= 0; di--) {
    const dr = deviceRects[di];
    for (const led of dr.leds) {
      if (Math.hypot(mx - led.cx, my - led.cy) <= led.r) {
        const next = scope.kind === "leds" && scope.id === dr.id && (e.shiftKey || e.ctrlKey)
          ? new Set(scope.indices)
          : new Set();
        if (next.has(led.idx) && (e.shiftKey || e.ctrlKey)) {
          next.delete(led.idx);
        } else {
          next.add(led.idx);
        }
        scope = next.size > 0 ? { kind: "leds", id: dr.id, indices: next } : { kind: "device", id: dr.id };
        renderAll();
        return;
      }
    }
  }

  // Bei "Verschieben" (und ohne Shift): Geräte-Karte ziehen
  if (interactionMode === "move" && !e.shiftKey) {
    for (let di = deviceRects.length - 1; di >= 0; di--) {
      const dr = deviceRects[di];
      if (mx >= dr.x && mx <= dr.x + dr.w && my >= dr.y && my <= dr.y + dr.h) {
        dragState = { type: "card", id: dr.id, ox: mx - dr.x, oy: my - dr.y, w: dr.w, h: dr.h };
        scope = { kind: "device", id: dr.id };
        renderAll();
        return;
      }
    }
  }

  // Sonst Auswahlrechteck für LEDs starten
  dragState = { type: "marquee", x0: mx, y0: my, x1: mx, y1: my };
});

window.addEventListener("mousemove", (e) => {
  if (!dragState) return;
  const [mx, my] = canvasCoords(e);
  if (dragState.type === "card") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const nx = Math.max(0.05, Math.min(0.95, (mx - dragState.ox + dragState.w / 2) / W));
    const ny = Math.max(0.05, Math.min(0.95, (my - dragState.oy + dragState.h / 2) / H));
    const prof = activeProfile();
    if (!prof.devices[dragState.id]) prof.devices[dragState.id] = deviceConfig(dragState.id);
    prof.devices[dragState.id].canvas_pos = [nx, ny];
  } else if (dragState.type === "marquee") {
    dragState.x1 = mx;
    dragState.y1 = my;
  }
});

window.addEventListener("mouseup", async () => {
  if (!dragState) return;
  const st = dragState;
  dragState = null;

  if (st.type === "card") {
    const pos = deviceConfig(st.id).canvas_pos;
    if (pos) {
      store = await invoke("set_device_settings", { deviceId: st.id, canvasPos: pos });
    }
  } else if (st.type === "marquee") {
    const xMin = Math.min(st.x0, st.x1);
    const xMax = Math.max(st.x0, st.x1);
    const yMin = Math.min(st.y0, st.y1);
    const yMax = Math.max(st.y0, st.y1);
    if (xMax - xMin > 6 || yMax - yMin > 6) {
      // LEDs des ersten getroffenen Geräts im Rechteck auswählen
      for (const dr of deviceRects) {
        const hits = dr.leds.filter((l) => l.cx >= xMin && l.cx <= xMax && l.cy >= yMin && l.cy <= yMax).map((l) => l.idx);
        if (hits.length > 0) {
          scope = { kind: "leds", id: dr.id, indices: new Set(hits) };
          renderAll();
          break;
        }
      }
    }
  }
});

// --- Header- & Modal-Events ---

function openModal(titleText, placeholder = "") {
  return new Promise((resolve) => {
    const modal = document.getElementById("modal");
    const inp = document.getElementById("modal-input");
    document.getElementById("modal-title").textContent = titleText;
    inp.value = placeholder;
    modal.classList.remove("hidden");
    inp.focus();

    const close = (val) => {
      modal.classList.add("hidden");
      resolve(val);
    };
    document.getElementById("modal-cancel").onclick = () => close(null);
    document.getElementById("modal-ok").onclick = () => close(inp.value.trim() || null);
    inp.onkeydown = (ev) => {
      if (ev.key === "Enter") close(inp.value.trim() || null);
      if (ev.key === "Escape") close(null);
    };
  });
}

document.getElementById("profile-select").onchange = async (e) => {
  store = await invoke("switch_profile", { name: e.target.value });
  renderAll();
};

document.getElementById("btn-save-profile").onclick = async () => {
  const name = await openModal("Profil speichern als", store.active_profile);
  if (name) {
    store = await invoke("save_profile_as", { name });
    renderAll();
  }
};

document.getElementById("chk-auto-audio").onchange = async (e) => {
  const prof = activeProfile();
  store = await invoke("set_audio_settings", {
    autoAudio: e.target.checked,
    player: prof.player,
    stopDelay: prof.stop_delay,
  });
};

document.getElementById("chk-autostart").onchange = async (e) => {
  const target = e.target;
  const want = target.checked;
  target.disabled = true;
  try {
    target.checked = await invoke("set_autostart", { enabled: want });
  } catch (err) {
    target.checked = !want;
    alert("Autostart konnte nicht geändert werden (Administratorrechte erforderlich):\n" + err);
  } finally {
    target.disabled = false;
  }
};

document.getElementById("btn-reset-layout").onclick = async () => {
  store = await invoke("reset_canvas_layout");
  renderAll();
};

document.getElementById("btn-global-scope").onclick = () => {
  scope = { kind: "global" };
  renderAll();
};

document.getElementById("btn-hardware-scope").onclick = () => {
  scope = { kind: "hardware" };
  renderAll();
};

document.getElementById("btn-add-group").onclick = async () => {
  const name = await openModal("Neue Zone / Gruppe anlegen", "Gehäuse");
  if (name) {
    store = await invoke("set_group_effect", { group: name, effect: { ...activeProfile().global } });
    scope = { kind: "group", name };
    renderAll();
  }
};

document.getElementById("mode-move").onclick = () => {
  interactionMode = "move";
  document.getElementById("mode-move").classList.add("active");
  document.getElementById("mode-select").classList.remove("active");
};

document.getElementById("mode-select").onclick = () => {
  interactionMode = "select";
  document.getElementById("mode-select").classList.add("active");
  document.getElementById("mode-move").classList.remove("active");
};

// --- Splashscreen ---

const SPLASH_DURATION_MS = 2000;

function dismissSplash() {
  const splash = document.getElementById("splash-screen");
  if (!splash) return;
  splash.classList.add("fade-out");
  splash.setAttribute("aria-hidden", "true");
  setTimeout(() => splash.remove(), 400);
}

setTimeout(dismissSplash, SPLASH_DURATION_MS);

// --- Initialisierung & 30-FPS-Preview-Stream ---

async function init() {
  resizeCanvas();
  window.addEventListener("resize", resizeCanvas);

  devices = await invoke("get_devices");
  store = await invoke("get_store");
  document.getElementById("chk-autostart").checked = await invoke("get_autostart");
  renderAll();

  const uniqueHw = new Map();
  for (const d of devices) {
    if (!uniqueHw.has(d.hw_id)) uniqueHw.set(d.hw_id, d.connected);
  }
  const connected = Array.from(uniqueHw.values()).filter(Boolean).length;
  document.getElementById("stat-devices").textContent = `${connected} / ${uniqueHw.size} Geräte`;

  const channel = new Channel();
  channel.onmessage = (pkt) => {
    latestPreview = pkt;
    if (Array.isArray(pkt.connected_hw)) {
      const connSet = new Set(pkt.connected_hw);
      let changed = false;
      const hwSeen = new Map();
      for (const d of devices) {
        const next = connSet.has(d.hw_id);
        if (d.connected !== next) {
          d.connected = next;
          changed = true;
        }
        if (!hwSeen.has(d.hw_id)) hwSeen.set(d.hw_id, next);
      }
      if (changed) {
        renderSidebarLeft();
        const connCount = Array.from(hwSeen.values()).filter(Boolean).length;
        document.getElementById("stat-devices").textContent = `${connCount} / ${hwSeen.size} Geräte`;
      }
    }
    document.getElementById("stat-fps").textContent = `${pkt.fps.toFixed(1)} FPS`;
    document.getElementById("stat-audio").textContent = pkt.audio_active ? "Audio: Aktiv" : "Audio: Bereit";
    document.getElementById("stat-sensors").textContent =
      `CPU ${Math.round(pkt.cpu * 100)}% · GPU ${Math.round(pkt.gpu * 100)}% · RAM ${Math.round(pkt.ram * 100)}% · Wasser ${pkt.liquid.toFixed(1)} °C`;
  };
  await invoke("start_preview_stream", { channel });

  await listen("store-updated", async () => {
    store = await invoke("get_store");
    renderAll();
  });

  requestAnimationFrame(drawCanvas);
}

init();
