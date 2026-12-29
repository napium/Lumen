const { invoke, Channel } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const escHtml = (s) =>
  String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

const SCENES = [
  { id: "cyberpunk", label: "Cyberpunk", grad: "linear-gradient(90deg,#00f0ff,#ff007f,#7b2cbf)", cfg: { effect: "gradient", color: "00F0FF", gradient_stops: ["00F0FF", "FF007F", "7B2CBF"], speed: 0.45, brightness: 235 } },
  { id: "sunset", label: "Sunset", grad: "linear-gradient(90deg,#ff5e1a,#ff006e,#8338ec)", cfg: { effect: "gradient", color: "FF5E1A", gradient_stops: ["FF5E1A", "FF006E", "8338EC"], speed: 0.25, brightness: 220 } },
  { id: "arctic", label: "Arctic Ice", grad: "linear-gradient(90deg,#e0f2fe,#38bdf8,#1d4ed8)", cfg: { effect: "gradient", color: "38BDF8", gradient_stops: ["E0F2FE", "38BDF8", "1D4ED8"], speed: 0.3, brightness: 215 } },
  { id: "matrix", label: "Matrix", grad: "linear-gradient(90deg,#052e16,#10b981,#a3e635)", cfg: { effect: "aurora", color: "10B981", gradient_stops: ["052E16", "10B981", "A3E635"], speed: 0.4, brightness: 210 } },
  { id: "studio", label: "Warm Studio", grad: "linear-gradient(90deg,#fed7aa,#fbbf24)", cfg: { effect: "static", color: "FFD8B0", gradient_stops: ["FFD8B0", "FBBF24"], speed: 0.2, brightness: 165 } },
  { id: "stealth", label: "Stealth", grad: "#14161b", cfg: { effect: "off", color: "000000", gradient_stops: ["000000", "000000"], speed: 0.2, brightness: 0 } },
];

let uiLang = localStorage.getItem("lumen.lang") || "de";
const I18N = {
  en: {
    profile: "Profile",
    saveAs: "Save as new profile…",
    global: "Global",
    offline: "Offline",
    groups: "Groups",
    addGroup: "+ Group",
    devices: "Devices",
    scan: "Scan",
    move: "Move",
    selectLeds: "Select LEDs",
    chassis: "Chassis",
    snap: "Grid",
    hoverTest: "Flash test",
    hintMove: ["Drag cards to place them", "<kbd>Space</kbd> + drag to pan", "Scroll to zoom", "Right-click for menu"],
    hintSelect: ["Click an LED to pick its color", "Drag to select several", "<kbd>Ctrl</kbd> <kbd>A</kbd> all LEDs", "<kbd>Del</kbd> back to effect"],
    noGroups: "No groups yet. Devices in a group share one effect. Create one and drag devices onto it.",
    noDevices: "No devices found yet. Use “Scan” to look for RGB hardware.",
    oneDevice: "1 device",
    ownEffect: "Own effect",
    disconnected: "Disconnected",
    brightness: "Brightness",
    brightnessTip: "Brightness (double-click: 100%)",
    roomLights: "Smart home & room lights",
    allDevices: "All devices",
    group: "Group",
    device: "Device",
    selection: "Selection",
    withoutLumen: "Without Lumen",
    offlineTitle: "Offline light",
    fxTitle: "Effect",
    catColor: "Basic",
    catMotion: "Motion",
    catReactive: "Reactive",
    catSensors: "Sensors",
    catAudio: "Audio",
    direction: "Direction",
    dirForward: "Left to right",
    dirBackward: "Right to left",
    dirVertical: "Bottom to top",
    speed: "Speed",
    source: "Effect source",
    inheritFrom: "From",
    editSource: "Edit effect of",
    calibration: "Color calibration",
    settingsTitle: "Settings & Modules",
    close: "Close",
    scenes: "Scenes",
  },
  de: {
    profile: "Profil",
    saveAs: "Als neues Profil speichern…",
    global: "Global",
    offline: "Offline",
    groups: "Gruppen",
    addGroup: "+ Gruppe",
    devices: "Geräte",
    scan: "Erkennen",
    move: "Verschieben",
    selectLeds: "LEDs wählen",
    chassis: "Gehäuse",
    snap: "Raster",
    hoverTest: "Blitz-Test",
    hintMove: ["Karten ziehen zum Platzieren", "<kbd>Leertaste</kbd> + Ziehen verschiebt", "Mausrad zoomt", "Rechtsklick öffnet das Menü"],
    hintSelect: ["Klick auf eine LED wählt ihre Farbe", "Ziehen wählt mehrere", "<kbd>Strg</kbd> <kbd>A</kbd> alle LEDs", "<kbd>Entf</kbd> zurück auf Effekt"],
    noGroups: "Noch keine Gruppen. Geräte einer Gruppe teilen sich einen Effekt: Gruppe anlegen und Geräte daraufziehen.",
    noDevices: "Noch keine Geräte gefunden. Über „Erkennen“ nach RGB-Hardware suchen.",
    oneDevice: "1 Gerät",
    ownEffect: "Eigener Effekt",
    disconnected: "Getrennt",
    brightness: "Helligkeit",
    brightnessTip: "Helligkeit (Doppelklick: 100 %)",
    roomLights: "Smart Home & Raumlicht",
    allDevices: "Alle Geräte",
    group: "Gruppe",
    device: "Gerät",
    selection: "Auswahl",
    withoutLumen: "Wenn Lumen nicht läuft",
    offlineTitle: "Offline-Licht",
    fxTitle: "Effekt",
    catColor: "Basis",
    catMotion: "Bewegung",
    catReactive: "Reaktiv",
    catSensors: "Sensoren",
    catAudio: "Audio",
    direction: "Richtung",
    dirForward: "Von links nach rechts",
    dirBackward: "Von rechts nach links",
    dirVertical: "Von unten nach oben",
    speed: "Geschwindigkeit",
    source: "Effekt-Quelle",
    inheritFrom: "Von",
    editSource: "Effekt bearbeiten:",
    calibration: "Farbkalibrierung",
    settingsTitle: "Einstellungen & Module",
    close: "Schließen",
    scenes: "Szenen",
  },
};
const tr = (k) => (I18N[uiLang] && I18N[uiLang][k]) || I18N.de[k] || k;

function applyLanguage() {
  const setTxt = (sel, txt) => {
    const el = document.querySelector(sel);
    if (el) el.textContent = txt;
  };
  setTxt(".toolbar-lbl", tr("profile"));
  const save = document.getElementById("btn-save-profile");
  save.title = tr("saveAs");
  save.setAttribute("aria-label", tr("saveAs"));
  setTxt("#lbl-groups", tr("groups"));
  setTxt("#lbl-devices", tr("devices"));
  setTxt("#btn-global-scope", tr("global"));
  setTxt("#btn-hardware-scope", tr("offline"));
  setTxt("#btn-add-group", tr("addGroup"));
  setTxt("#btn-scan-hardware span", tr("scan"));
  setTxt("#mode-move span", tr("move"));
  setTxt("#mode-select span", tr("selectLeds"));
  setTxt("#btn-toggle-chassis", tr("chassis"));
  setTxt("#btn-toggle-snap", tr("snap"));
  setTxt("#btn-toggle-test", tr("hoverTest"));
  setTxt("#settings-modal-title", tr("settingsTitle"));
  showHint();
}

// Screen-Sync (Ambilight) ist unter Linux nicht verfügbar und wird dort ausgeblendet
const NO_SCREEN_SYNC = /linux/i.test(navigator.userAgent) && !/android/i.test(navigator.userAgent);

const EFFECTS = [
  { id: "system", label: "System", sub: "Sensoren", color: false, speed: false, grad: "linear-gradient(135deg,#3b82f6,#10b981,#f59e0b)" },
  { id: "static", label: "Statisch", sub: "Einzelfarbe", color: true, speed: false, grad: "#00e5ff" },
  { id: "gradient", label: "Verlauf", sub: "Multi-Stop", color: true, speed: true, grad: "linear-gradient(90deg,#00e5ff,#7b2cbf,#ff0080)" },
  { id: "breathe", label: "Atmen", sub: "Pulsieren", color: true, speed: true, grad: "radial-gradient(circle,#7dd3fc,#1e293b)" },
  { id: "rainbow", label: "Regenbogen", sub: "Welle", color: false, speed: true, grad: "linear-gradient(90deg,#ef4444,#eab308,#22c55e,#06b6d4,#6366f1,#ec4899)" },
  { id: "comet", label: "Komet", sub: "Schweif", color: true, speed: true, grad: "linear-gradient(90deg,#111827 20%,#38bdf8 85%,#ffffff)" },
  { id: "fire", label: "Feuer", sub: "Flammen", color: false, speed: true, grad: "linear-gradient(0deg,#dc2626,#f97316,#fde047)" },
  { id: "aurora", label: "Aurora", sub: "Nordlicht", color: false, speed: true, grad: "linear-gradient(135deg,#06b6d4,#10b981,#8b5cf6)" },
  { id: "tetris", label: "Tetris (RAM)", sub: "4×10 Bot", color: false, speed: true, grad: "conic-gradient(#06b6d4 25%,#a855f7 50%,#eab308 75%,#22c55e)" },
  { id: "tetris_fans", label: "Tetris (Lüfter)", sub: "3×9 Front", color: false, speed: true, grad: "conic-gradient(#f97316 25%,#06b6d4 50%,#ec4899 75%,#eab308)" },
  { id: "ambilight", label: "Screen-Sync", sub: "Ambilight", color: false, speed: false, grad: "linear-gradient(135deg,#38bdf8,#c084fc,#fb7185)" },
  { id: "reactive", label: "Eingabe-Puls", sub: "Tast./Maus", color: true, speed: true, grad: "radial-gradient(circle,#38bdf8,#111827 72%)" },
  { id: "temp", label: "Wassertemp", sub: "28–45 °C", color: false, speed: false, grad: "linear-gradient(90deg,#2563eb,#06b6d4,#ef4444)" },
  { id: "cpu", label: "CPU-Last", sub: "Auslastung", color: false, speed: false, grad: "linear-gradient(90deg,#2563eb,#f59e0b,#ef4444)" },
  { id: "gpu", label: "GPU-Last", sub: "Auslastung", color: false, speed: false, grad: "linear-gradient(90deg,#06b6d4,#f97316,#ef4444)" },
  { id: "ram", label: "RAM-Pegel", sub: "Balken", color: false, speed: false, grad: "linear-gradient(0deg,#22c55e,#eab308,#ef4444)" },
  { id: "audio", label: "Audio Welle", sub: "Spektrum", color: false, speed: false, grad: "linear-gradient(90deg,#6366f1,#ec4899,#f43f5e)" },
  { id: "audio_pulse", label: "Audio Bass", sub: "Beat-Pulse", color: true, speed: false, grad: "radial-gradient(circle,#ec4899,#1e1b4b)" },
  { id: "audio_vu", label: "Audio VU", sub: "Pegel-Bar", color: false, speed: false, grad: "linear-gradient(0deg,#22c55e,#f59e0b,#ef4444)" },
  { id: "off", label: "Aus", sub: "Dunkel", color: false, speed: false, grad: "#181a20" },
].filter((e) => !(NO_SCREEN_SYNC && e.id === "ambilight"));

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
  { hw_id: "mouse", label: "Maus (Logitech Lightspeed)", note: "Statisch / Aus bis getrennt", supportsAnim: false },
  { hw_id: "macropad", label: "0xCB 1337 (Makropad)", note: "VialRGB EEPROM (Boot & Offline)", supportsAnim: true },
];

const DEV_ICONS = {
  fans: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.2"/><path d="M12 9.8c0-3 2.5-5 4.5-4.3M14.2 12c3 0 5 2.5 4.3 4.5M12 14.2c0 3-2.5 5-4.5 4.3M9.8 12c-3 0-5-2.5-4.3-4.5"/></svg>`,
  board: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="5" height="5" rx="1"/><path d="M16 8v4M8 16h8"/></svg>`,
  aio: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4.2"/></svg>`,
  ram: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="4" y="4" width="3" height="16" rx="1"/><rect x="10.5" y="4" width="3" height="16" rx="1"/><rect x="17" y="4" width="3" height="16" rx="1"/></svg>`,
  gpu: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="2" y="7" width="20" height="10" rx="2"/><circle cx="8" cy="12" r="2.5"/><circle cx="15" cy="12" r="2.5"/></svg>`,
  pad: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M6 9h12a4 4 0 0 1 3.8 5.2l-1 3A2 2 0 0 1 17 17l-1.5-2h-7L7 17a2 2 0 0 1-3.8.2l-1-3A4 4 0 0 1 6 9z"/></svg>`,
  macropad: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="4" y="4" width="16" height="16" rx="2"/><circle cx="16.5" cy="8.5" r="2"/><path d="M8 9h4M8 14h2M14 14h2M8 17h2M14 17h2"/></svg>`,
  mouse: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 3v6"/></svg>`,
  smarthome: `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.8 10.6c.7.6 1.2 1.4 1.3 2.4h5c.1-1 .6-1.8 1.3-2.4A6 6 0 0 0 12 3z"/></svg>`,
};

// Reihenfolge und Gruppierung der Effekt-Kacheln
const FX_CATEGORIES = [
  ["catColor", ["static", "gradient", "breathe", "off"]],
  ["catMotion", ["rainbow", "comet", "fire", "aurora", "tetris", "tetris_fans"]],
  ["catReactive", ["ambilight", "reactive"]],
  ["catSensors", ["system", "temp", "cpu", "gpu", "ram"]],
  ["catAudio", ["audio", "audio_pulse", "audio_vu"]],
];

let devices = [];
let store = null;
let latestPreview = null;
let autostartEnabled = false;
let hwApplyStatus = null;
let copiedLedColor = null;

let scope = { kind: "global" };
let selectedDeviceIds = new Set();
let lastClickedDeviceId = null;
let interactionMode = "move";
let showChassis = true;
let showScreenMode = "auto"; // "auto" | "on" | "off"
let snapEnabled = true;
let hoverTestEnabled = false;
let lastFlashedKey = "";
let lastFlashAt = 0;

let settingsTab = "general";
let haDiscovered = [];
let aioTelemetry = null;
let boardFans = null;
let openRgbList = [];
let pluginsList = [];
let forgePlan = null;

let cam = { zoom: 1.0, panX: 0, panY: 0 };
let snapGuides = { x: null, y: null };
let spacePanActive = false;
let listDrag = null;
let suppressNextListClick = false;
const DRAG_GRIP_SVG = `<svg viewBox="0 0 10 14" width="10" height="14" fill="currentColor" aria-hidden="true"><circle cx="2.5" cy="2.5" r="1.1"/><circle cx="7.5" cy="2.5" r="1.1"/><circle cx="2.5" cy="7" r="1.1"/><circle cx="7.5" cy="7" r="1.1"/><circle cx="2.5" cy="11.5" r="1.1"/><circle cx="7.5" cy="11.5" r="1.1"/></svg>`;

const undoStack = [];
const redoStack = [];
let undoTimer = null;

const canvas = document.getElementById("preview-canvas");
const ctx = canvas.getContext("2d");
const eqCanvas = document.getElementById("eq-canvas");
const eqCtx = eqCanvas.getContext("2d");
const wrap = document.getElementById("canvas-wrap");
let deviceRects = [];
let roomNodeRects = [];
let dragState = null;

// --- UI-Bausteine ---

const icon = (d, size = 16) =>
  `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
const ICONS = {
  pen: '<path d="M4 20l1-4L16.5 4.5l3 3L8 19z"/><path d="M14 7l3 3"/>',
  trash: '<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/>',
  check: '<circle cx="12" cy="12" r="9"/><path d="m8 12.3 2.8 2.7L16 9.5"/>',
  alert: '<path d="M12 4 2.8 19.5h18.4z"/><path d="M12 10v4.5M12 17v.2"/>',
  right: '<path d="M4 12h16M14 6l6 6-6 6"/>',
  left: '<path d="M20 12H4M10 6l-6 6 6 6"/>',
  up: '<path d="M12 20V4M6 10l6-6 6 6"/>',
  general: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  modules: '<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><path d="M16.5 13.5v6M13.5 16.5h6"/>',
  automation: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3.5 2"/>',
  smarthome: '<path d="M4 11 12 4l8 7v9H4z"/><path d="M12 11.5v5M9.5 14h5"/>',
  nanoleaf: '<path d="M12 3l7.8 4.5v9L12 21l-7.8-4.5v-9z"/><path d="M12 12v9M12 12l7.8-4.5M12 12 4.2 7.5"/>',
  plugins: '<path d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14"/>',
  about: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 7.8v.2"/>',
  cooling: '<path d="M12 3s6 6.5 6 11a6 6 0 0 1-12 0c0-4.500 6-11 6-11z"/><path d="M9 14.500a3 3 0 0 0 3 3"/>',
  boardfans: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2"/><path d="M12 10c0-3 2-5 4-4.500M14 12c3 0 5 2 4.500 4M12 14c0 3-2 5-4 4.500M10 12c-3 0-5-2-4.500-4"/>',
};

const fxMeta = (id) => EFFECTS.find((e) => e.id === id) || EFFECTS[0];

// Vorschau eines Effekts mit den tatsächlich eingestellten Farben
function effectCss(eff) {
  const c = `#${(eff.color || "00E5FF").replace("#", "")}`;
  switch (eff.effect) {
    case "static": return c;
    case "gradient": {
      const stops = (eff.gradient_stops || []).map((s) => `#${String(s).replace("#", "")}`);
      return stops.length > 1 ? `linear-gradient(90deg, ${stops.join(", ")})` : c;
    }
    case "breathe":
    case "reactive":
    case "audio_pulse": return `radial-gradient(circle, ${c}, #12151f 85%)`;
    case "comet": return `linear-gradient(90deg, #12151f 15%, ${c} 82%, #ffffff)`;
    default: return fxMeta(eff.effect).grad;
  }
}

// Segmentierte Auswahl: options = [[wert, html, tooltip]]
function buildSegmented(options, value, onChange) {
  const el = document.createElement("div");
  el.className = "segmented";
  for (const [val, inner, tip] of options) {
    const b = document.createElement("button");
    b.type = "button";
    b.innerHTML = inner;
    if (tip) { b.title = tip; b.setAttribute("aria-label", tip); }
    b.classList.toggle("active", val === value);
    b.setAttribute("aria-pressed", String(val === value));
    b.onclick = () => {
      if (b.classList.contains("active")) return;
      for (const o of el.children) {
        o.classList.toggle("active", o === b);
        o.setAttribute("aria-pressed", String(o === b));
      }
      onChange(val);
    };
    el.appendChild(b);
  }
  return el;
}

// Gefüllter Anteil der Schieberegler (--p in %)
function syncRange(r) {
  const min = Number(r.min || 0), max = Number(r.max || 100);
  r.style.setProperty("--p", max > min ? (((Number(r.value) - min) / (max - min)) * 100).toFixed(1) : "0");
}

function initRangeFill() {
  const all = (root) => root.querySelectorAll('input[type="range"]').forEach(syncRange);
  document.addEventListener("input", (e) => { if (e.target.type === "range") syncRange(e.target); }, true);
  document.addEventListener("dblclick", (e) => { if (e.target.type === "range") setTimeout(() => syncRange(e.target), 0); }, true);
  new MutationObserver((muts) => {
    for (const m of muts) for (const n of m.addedNodes) if (n.nodeType === 1) all(n);
  }).observe(document.body, { childList: true, subtree: true });
  all(document);
}

// Karten per Tastatur bedienbar machen (Enter; die Leertaste verschiebt die 2D-Ansicht)
function makeCardFocusable(card) {
  card.tabIndex = 0;
  card.setAttribute("role", "button");
  card.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target === card) card.click();
  });
}

// Aktuelle Gerätefarbe als "r, g, b"; dunkle Farben werden angehoben, damit das Symbol lesbar bleibt
const liveColors = new Map();

function liveRgb(r, g, b) {
  if (r + g + b <= 18) return "";
  const k = Math.max(1, 200 / Math.max(r, g, b));
  return [r, g, b].map((v) => Math.min(255, Math.round(v * k * 0.84 + 41))).join(", ");
}

function applyLive(chip, key) {
  const card = chip.closest(".dev-card");
  const rgb = liveColors.get(key) || "";
  if (!card || card.dataset.liveRgb === rgb) return;
  card.dataset.liveRgb = rgb;
  card.classList.toggle("lit", rgb !== "");
  if (rgb) card.style.setProperty("--live", rgb);
}

// Farbstreifen im Inspector: LEDs der aktuellen Auswahl von links nach rechts
function updateFxLive() {
  const el = document.getElementById("fx-live");
  const buf = latestPreview?.rgb;
  if (!el || !buf) return;
  const prof = activeProfile();
  const inScope = (id) => {
    const cfg = deviceConfig(id);
    if (scope.kind === "global") return !cfg.group && !cfg.override_effect;
    if (scope.kind === "group") return cfg.group === scope.name && !cfg.override_effect;
    return id === scope.id;
  };
  const leds = [];
  for (const rect of deviceRects) {
    const dev = devices.find((d) => d.id === rect.id);
    if (!dev?.connected || dev.slot_index == null || !inScope(dev.id) || prof.devices[dev.id]?.enabled === false) continue;
    for (const l of rect.leds) {
      const o = (dev.rgb_base || 0) + l.idx * 3;
      if (o + 2 < buf.length) leds.push([l.cx, buf[o], buf[o + 1], buf[o + 2]]);
    }
  }
  let css = "";
  if (leds.length) {
    leds.sort((a, b) => a[0] - b[0]);
    const n = Math.min(20, leds.length);
    const cols = [];
    for (let i = 0; i < n; i++) {
      const part = leds.slice(Math.floor((i * leds.length) / n), Math.floor(((i + 1) * leds.length) / n));
      const avg = (k) => Math.round(part.reduce((s, p) => s + p[k], 0) / part.length);
      cols.push(`rgb(${avg(1)},${avg(2)},${avg(3)})`);
    }
    css = cols.length > 1 ? `linear-gradient(90deg, ${cols.join(", ")})` : cols[0];
  }
  css = css || el.dataset.fallback;
  if (el.dataset.css !== css) {
    el.dataset.css = css;
    el.style.background = css;
  }
}

// Bedienhilfe der 2D-Ansicht: passt zum Modus und blendet sich nach einer Weile aus
let hintTimer = null;

function showHint(ms = 9000) {
  const el = document.getElementById("viewport-hint");
  if (!el) return;
  el.innerHTML = tr(interactionMode === "select" ? "hintSelect" : "hintMove").map((t) => `<span>${t}</span>`).join("");
  el.classList.remove("away");
  clearTimeout(hintTimer);
  hintTimer = setTimeout(() => el.classList.add("away"), ms);
}

function toast(text, kind = "ok") {
  const host = document.getElementById("toast-container");
  if (!host) return;
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.setAttribute("role", kind === "err" ? "alert" : "status");
  el.innerHTML = `${icon(kind === "err" ? ICONS.alert : ICONS.check, 18)}<span>${escHtml(text)}</span>`;
  host.appendChild(el);
  setTimeout(() => {
    el.style.opacity = "0";
    el.style.transition = "opacity 0.2s ease";
    setTimeout(() => el.remove(), 220);
  }, kind === "err" ? 5200 : 2600);
}

function updateUndoButtons() {
  document.getElementById("btn-undo").disabled = undoStack.length === 0;
  document.getElementById("btn-redo").disabled = redoStack.length === 0;
}

function pushUndoSnapshot(snapshotProfile) {
  undoStack.push(JSON.stringify(snapshotProfile));
  if (undoStack.length > 35) undoStack.shift();
  redoStack.length = 0;
  updateUndoButtons();
}

function scheduleUndoSnapshot() {
  if (!store || undoTimer) return;
  const snap = structuredClone(activeProfile());
  undoTimer = setTimeout(() => {
    undoTimer = null;
  }, 450);
  pushUndoSnapshot(snap);
}

async function applyProfileSnapshot(profObj) {
  store = await invoke("set_global_effect", { effect: profObj.global });
  for (const [g, eff] of Object.entries(profObj.groups || {})) {
    store = await invoke("set_group_effect", { group: g, effect: eff });
  }
  for (const [id, d] of Object.entries(profObj.devices || {})) {
    store = await invoke("set_device_settings", {
      deviceId: id,
      enabled: d.enabled,
      brightness: d.brightness,
      group: d.group,
      overrideEffect: d.override_effect,
      clearOverride: d.override_effect === null || d.override_effect === undefined,
      canvasPos: d.canvas_pos || undefined,
      anchor: d.anchor || "",
    });
    const ovEntries = Object.entries(d.led_overrides || {});
    store = await invoke("clear_all_led_overrides", { deviceId: id });
    for (const [idxStr, hex] of ovEntries) {
      store = await invoke("set_led_colors", { deviceId: id, indices: [Number(idxStr)], color: hex });
    }
  }
  renderAll();
}

async function doUndo() {
  if (undoStack.length === 0) return;
  redoStack.push(JSON.stringify(activeProfile()));
  const prev = JSON.parse(undoStack.pop());
  updateUndoButtons();
  await applyProfileSnapshot(prev);
  toast("Schritt rückgängig gemacht");
}

async function doRedo() {
  if (redoStack.length === 0) return;
  undoStack.push(JSON.stringify(activeProfile()));
  const next = JSON.parse(redoStack.pop());
  updateUndoButtons();
  await applyProfileSnapshot(next);
  toast("Schritt wiederhergestellt");
}

function activeProfile() {
  return store.profiles.find((p) => p.name === store.active_profile) || store.profiles[0];
}

function deviceConfig(id) {
  const p = activeProfile();
  return p.devices[id] || { enabled: true, brightness: 255, group: "", override_effect: null, led_overrides: {}, canvas_pos: null };
}

function getBoxSize(dev) {
  if (dev.id === "fans_rear") return [100, 116];
  if (dev.id === "fans_top") return [184, 116];
  if (dev.id === "fans_front") return [100, 284];
  if (dev.id === "ram") return [126, 152];
  if (dev.id === "aio") return [118, 134];
  if (dev.id === "gpu") return [214, 76];
  if (dev.id === "macropad") return [158, 118];
  if (dev.id === "pad") return [142, 82];
  if (dev.id === "mouse") return [96, 112];
  return [138, 78];
}

function sortByOrder(items, order, keyFn) {
  if (!Array.isArray(order) || order.length === 0) return items.slice();
  const rank = new Map();
  order.forEach((k, idx) => rank.set(k, idx));
  return items
    .map((item, idx) => ({ item, idx, r: rank.has(keyFn(item)) ? rank.get(keyFn(item)) : Infinity }))
    .sort((a, b) => (a.r !== b.r ? a.r - b.r : a.idx - b.idx))
    .map((x) => x.item);
}

function getOrderedDevices() {
  return sortByOrder(devices, store?.device_order, (d) => d.id);
}

function getCanvasPos(dev) {
  const cfg = deviceConfig(dev.id);
  return cfg.canvas_pos || dev.default_canvas_pos;
}

function getRoomNodes() {
  if (!store) return [];
  const mods = getModules();
  const nodes = [];
  if (mods.smarthome && store.smarthome) {
    (store.smarthome.ha_entities || []).forEach((ent, index) => {
      if (!ent.entity_id) return;
      nodes.push({
        nodeType: "ha",
        index,
        id: ent.entity_id,
        label: ent.label || ent.entity_id,
        sub: ent.entity_id,
        badge: "Home Assistant",
        enabled: ent.enabled !== false,
        group: ent.group || "",
        sample_pos: Array.isArray(ent.sample_pos) && ent.sample_pos.length >= 2 ? ent.sample_pos : [0.5, 0.5],
        previewKey: `ha:${ent.entity_id}`,
        raw: ent,
      });
    });
    (store.smarthome.yeelights || []).forEach((y, index) => {
      if (!y.ip) return;
      nodes.push({
        nodeType: "yeelight",
        index,
        id: y.ip,
        label: y.name || y.ip,
        sub: y.ip,
        badge: "Yeelight",
        enabled: y.enabled !== false,
        group: y.group || "",
        sample_pos: Array.isArray(y.sample_pos) && y.sample_pos.length >= 2 ? y.sample_pos : [0.5, 0.5],
        previewKey: `yeelight:${y.ip}`,
        raw: y,
      });
    });
    (store.smarthome.wleds || []).forEach((w, index) => {
      if (!w.host) return;
      nodes.push({
        nodeType: "wled",
        index,
        id: w.host,
        label: w.name || w.host,
        sub: `${w.host} · ${w.led_count || 60} LEDs`,
        badge: "WLED",
        enabled: w.enabled !== false,
        group: w.group || "",
        sample_pos: Array.isArray(w.sample_pos) && w.sample_pos.length >= 2 ? w.sample_pos : [0.5, 0.2],
        previewKey: `wled:${w.host}`,
        raw: w,
      });
    });
  }
  if (mods.openrgb_bridge && store.smarthome) {
    (store.smarthome.openrgb_nodes || []).forEach((o, index) => {
      if (!o.key) return;
      nodes.push({
        nodeType: "openrgb",
        index,
        id: o.key,
        label: o.name || o.key,
        sub: `${o.key} · ${o.led_count} LEDs`,
        badge: "OpenRGB",
        enabled: o.enabled !== false,
        group: o.group || "",
        sample_pos: Array.isArray(o.sample_pos) && o.sample_pos.length >= 2 ? o.sample_pos : [0.5, 0.5],
        previewKey: `openrgb:${o.key}`,
        raw: o,
      });
    });
  }
  if (mods.nanoleaf && store.nanoleaf?.devices?.length) {
    store.nanoleaf.devices.forEach((nd, index) => {
      if (!nd.panels?.length) return;
      nodes.push({
        nodeType: "nanoleaf",
        index,
        id: nd.id || nd.ip || String(index),
        label: nd.name || nd.ip || "Nanoleaf",
        sub: `${nd.ip} · ${nd.panels.length} Panels`,
        badge: "Nanoleaf",
        enabled: nd.enabled !== false,
        group: nd.group || "",
        sample_pos: Array.isArray(nd.sample_pos) && nd.sample_pos.length >= 2 ? nd.sample_pos : [0.5, 0.25],
        previewKey: `nanoleaf:${nd.id}`,
        raw: nd,
      });
    });
  }
  return sortByOrder(nodes, store?.device_order, (n) => n.previewKey);
}

function nextRoomSamplePos(sh) {
  const existing = [];
  for (const e of sh?.ha_entities || []) if (Array.isArray(e.sample_pos)) existing.push(e.sample_pos);
  for (const y of sh?.yeelights || []) if (Array.isArray(y.sample_pos)) existing.push(y.sample_pos);
  for (const w of sh?.wleds || []) if (Array.isArray(w.sample_pos)) existing.push(w.sample_pos);
  for (const o of sh?.openrgb_nodes || []) if (Array.isArray(o.sample_pos)) existing.push(o.sample_pos);
  for (const n of store?.nanoleaf?.devices || []) if (Array.isArray(n.sample_pos)) existing.push(n.sample_pos);

  const candidates = [
    [0.16, 0.12], [0.84, 0.12], [0.08, 0.30], [0.92, 0.30],
    [0.08, 0.62], [0.92, 0.62], [0.32, 0.90], [0.68, 0.90],
    [0.50, 0.08], [0.50, 0.92], [0.32, 0.10], [0.68, 0.10],
  ];
  for (const c of candidates) {
    if (existing.every((p) => Math.hypot(p[0] - c[0], p[1] - c[1]) >= 0.11)) {
      return c;
    }
  }
  const n = existing.length;
  return [
    Number((0.12 + ((n * 0.19) % 0.76)).toFixed(3)),
    Number((0.12 + ((Math.floor(n / 4) * 0.22) % 0.76)).toFixed(3)),
  ];
}

async function saveRoomTarget(nodeType) {
  if (nodeType === "nanoleaf") {
    store = await invoke("set_nanoleaf_settings", { nanoleaf: store.nanoleaf });
  } else {
    store = await invoke("set_smarthome_settings", { smarthome: store.smarthome });
  }
}

// --- UI Rendering ---

function renderHeader() {
  const sel = document.getElementById("profile-select");
  sel.innerHTML = "";
  for (const p of store.profiles) {
    const opt = document.createElement("option");
    opt.value = p.name;
    opt.textContent = p.name === store.default_profile ? `★ ${p.name}` : p.name;
    if (p.name === store.active_profile) opt.selected = true;
    sel.appendChild(opt);
  }
  document.getElementById("act-prof-default").textContent =
    store.active_profile === store.default_profile ? "Standardprofil aufheben" : "Als Standardprofil festlegen";
  updateUndoButtons();
}

function renderSidebarLeft() {
  const prof = activeProfile();
  document.getElementById("btn-global-scope").classList.toggle("active", scope.kind === "global");
  document.getElementById("btn-hardware-scope").classList.toggle("active", scope.kind === "hardware");
  const focused = document.activeElement?.closest?.(".sidebar-left") ? { ...document.activeElement.dataset } : {};
  const ledTxt = (n) => `${n} LED${n === 1 ? "" : "s"}`;

  const groupList = document.getElementById("group-list");
  groupList.innerHTML = "";
  const groupNames = Object.keys(prof.groups);
  if (groupNames.length === 0) {
    const empty = document.createElement("div");
    empty.className = "empty-note";
    empty.textContent = tr("noGroups");
    groupList.appendChild(empty);
  } else {
    const allRoomNodes = getRoomNodes();
    for (const gname of groupNames) {
      const card = document.createElement("div");
      card.className = "group-card" + (scope.kind === "group" && scope.name === gname ? " selected" : "");
      card.dataset.groupName = gname;
      makeCardFocusable(card);
      const hwMembers = devices.filter((d) => (prof.devices[d.id]?.group || "") === gname).length;
      const roomMembers = allRoomNodes.filter((n) => (n.group || "") === gname).length;
      const members = hwMembers + roomMembers;
      const audioExcl = (prof.audio_excluded_groups || []).includes(gname);
      const geff = prof.groups[gname];

      const swatch = document.createElement("span");
      swatch.className = "group-swatch";
      swatch.style.background = effectCss(geff).replace("90deg", "180deg");

      const info = document.createElement("div");
      info.className = "dev-info";
      const count = members === 1 ? tr("oneDevice") : `${members} ${tr("devices")}`;
      info.innerHTML = `<div class="dev-name">${escHtml(gname)}</div><div class="dev-meta"><span>${escHtml(count)} · ${escHtml(fxMeta(geff.effect).label)}${audioExcl ? " · Audio aus" : ""}</span></div>`;

      const acts = document.createElement("div");
      acts.className = "group-actions";
      const btnRen = document.createElement("button");
      btnRen.className = "btn btn-icon btn-ghost";
      btnRen.title = "Gruppe umbenennen";
      btnRen.setAttribute("aria-label", btnRen.title);
      btnRen.innerHTML = icon(ICONS.pen, 14);
      btnRen.onclick = async (e) => {
        e.stopPropagation();
        const next = await openModal("Gruppe umbenennen", gname);
        if (next && next !== gname) {
          try {
            store = await invoke("rename_group", { oldName: gname, newName: next });
            if (scope.kind === "group" && scope.name === gname) scope.name = next;
            renderAll();
            toast(`Gruppe umbenannt in "${next}"`);
          } catch (err) {
            toast(String(err), "err");
          }
        }
      };
      const btnDel = document.createElement("button");
      btnDel.className = "btn btn-icon btn-ghost btn-del";
      btnDel.title = "Gruppe löschen";
      btnDel.setAttribute("aria-label", btnDel.title);
      btnDel.innerHTML = icon(ICONS.trash, 14);
      btnDel.onclick = async (e) => {
        e.stopPropagation();
        if (!(await confirmModal("Gruppe löschen?", `„${gname}“ wird gelöscht. Die Geräte darin folgen danach wieder dem globalen Effekt.`, "Löschen"))) return;
        store = await invoke("delete_group", { name: gname });
        if (scope.kind === "group" && scope.name === gname) scope = { kind: "global" };
        renderAll();
        toast(`Gruppe "${gname}" gelöscht`);
      };
      acts.append(btnRen, btnDel);
      card.append(swatch, info, acts);
      card.onclick = () => {
        selectedDeviceIds.clear();
        scope = { kind: "group", name: gname };
        renderAll();
      };
      groupList.appendChild(card);
    }
  }

  // Gemeinsamer Kartenkopf: leuchtendes Symbol (zugleich Ziehgriff), Name, Metazeile, Schalter
  const buildCard = ({ key, group, iconSvg, label, meta, selected, enabled, missing, dotAttr, swTitle, onToggle }) => {
    const card = document.createElement("div");
    card.className = `dev-card${selected ? " selected" : ""}${enabled ? "" : " off"}${missing ? " missing" : ""}`;
    card.dataset.orderGroup = group;
    card.dataset.orderKey = key;
    makeCardFocusable(card);

    const row = document.createElement("div");
    row.className = "dev-row";
    row.innerHTML =
      `<span class="dev-chip" ${dotAttr}="${escHtml(key)}">${iconSvg}<span class="drag-handle" title="Ziehen zum Sortieren">${DRAG_GRIP_SVG}</span></span>` +
      `<div class="dev-info"><div class="dev-name" title="${escHtml(label)}">${escHtml(label)}</div><div class="dev-meta">${meta}</div></div>`;

    const sw = document.createElement("label");
    sw.className = "switch";
    sw.title = swTitle;
    sw.dataset.swKey = key;
    sw.onclick = (e) => e.stopPropagation();
    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.checked = enabled;
    toggle.setAttribute("aria-label", `${label}: ${swTitle}`);
    toggle.onchange = () => onToggle(toggle.checked);
    const track = document.createElement("span");
    track.className = "switch-track";
    sw.append(toggle, track);
    row.append(sw);
    card.append(row);
    applyLive(row.querySelector(".dev-chip"), key);
    return card;
  };

  const devList = document.getElementById("device-list");
  devList.innerHTML = "";
  if (!devices.length) {
    const empty = document.createElement("div");
    empty.className = "empty-note";
    empty.textContent = tr("noDevices");
    devList.appendChild(empty);
  }
  for (const dev of getOrderedDevices()) {
    const cfg = deviceConfig(dev.id);
    const isSel =
      selectedDeviceIds.has(dev.id) ||
      ((scope.kind === "device" || scope.kind === "leds") && scope.id === dev.id);
    const source = cfg.override_effect ? tr("ownEffect") : cfg.group || "Global";
    const card = buildCard({
      key: dev.id,
      group: "hardware",
      iconSvg: DEV_ICONS[dev.hw_id] || DEV_ICONS.board,
      label: dev.label,
      meta: (dev.connected ? `<span>${ledTxt(dev.led_count)}</span>` : `<span class="warn">${escHtml(tr("disconnected"))}</span>`) + `<span>· ${escHtml(source)}</span>`,
      selected: isSel,
      enabled: cfg.enabled,
      missing: !dev.connected,
      dotAttr: "data-hw-dot",
      swTitle: "Gerät an/aus",
      onToggle: async (on) => {
        pushUndoSnapshot(activeProfile());
        store = await invoke("set_device_settings", { deviceId: dev.id, enabled: on });
        renderSidebarLeft();
      },
    });

    const ctrl = document.createElement("div");
    ctrl.className = "dev-controls";
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = 0;
    slider.max = 255;
    slider.value = cfg.brightness;
    slider.title = tr("brightnessTip");
    slider.setAttribute("aria-label", `${dev.label}: ${tr("brightness")}`);
    slider.onclick = (e) => e.stopPropagation();
    slider.ondblclick = async (e) => {
      e.stopPropagation();
      pushUndoSnapshot(activeProfile());
      slider.value = 255;
      valLbl.textContent = "100%";
      store = await invoke("set_device_settings", { deviceId: dev.id, brightness: 255 });
    };
    const valLbl = document.createElement("span");
    valLbl.className = "mono";
    valLbl.textContent = `${Math.round((cfg.brightness / 255) * 100)}%`;
    slider.oninput = () => {
      scheduleUndoSnapshot();
      valLbl.textContent = `${Math.round((slider.value / 255) * 100)}%`;
      invoke("set_device_settings", { deviceId: dev.id, brightness: Number(slider.value) }).then((s) => (store = s));
    };
    ctrl.append(slider, valLbl);
    card.append(ctrl);

    card.onclick = (e) => {
      if (e.shiftKey && lastClickedDeviceId) {
        const ordered = getOrderedDevices().map((d) => d.id);
        const a = ordered.indexOf(lastClickedDeviceId);
        const b = ordered.indexOf(dev.id);
        if (a !== -1 && b !== -1) {
          const [lo, hi] = a <= b ? [a, b] : [b, a];
          if (!e.ctrlKey && !e.metaKey) selectedDeviceIds.clear();
          for (let i = lo; i <= hi; i++) selectedDeviceIds.add(ordered[i]);
        }
      } else if (e.ctrlKey || e.metaKey) {
        if (selectedDeviceIds.size === 0 && (scope.kind === "device" || scope.kind === "leds") && scope.id) {
          selectedDeviceIds.add(scope.id);
        }
        if (selectedDeviceIds.has(dev.id)) selectedDeviceIds.delete(dev.id);
        else selectedDeviceIds.add(dev.id);
        lastClickedDeviceId = dev.id;
      } else {
        selectedDeviceIds = new Set([dev.id]);
        lastClickedDeviceId = dev.id;
      }
      if (selectedDeviceIds.size > 1) {
        scope = { kind: "devices" };
      } else if (selectedDeviceIds.size === 1) {
        scope = { kind: "device", id: Array.from(selectedDeviceIds)[0] };
      } else {
        scope = { kind: "global" };
      }
      renderAll();
    };
    devList.appendChild(card);
  }

  const roomNodes = getRoomNodes();
  if (roomNodes.length > 0) {
    const shHead = document.createElement("div");
    shHead.className = "section-head";
    shHead.style.marginTop = "8px";
    shHead.innerHTML = `<span>${escHtml(tr("roomLights"))}</span>`;
    devList.appendChild(shHead);

    for (const node of roomNodes) {
      const px = Math.round(node.sample_pos[0] * 100);
      const py = Math.round(node.sample_pos[1] * 100);
      const rightTxt = node.group ? escHtml(node.group) : `${px}% · ${py}%`;
      const card = buildCard({
        key: node.previewKey,
        group: "room",
        iconSvg: DEV_ICONS.smarthome,
        label: node.label,
        meta: `<span>${escHtml(node.badge)} ·</span><span data-room-pos="${escHtml(node.previewKey)}">${rightTxt}</span>`,
        selected: scope.kind === "smarthome" && scope.nodeType === node.nodeType && scope.index === node.index,
        enabled: Boolean(node.enabled),
        missing: false,
        dotAttr: "data-room-dot",
        swTitle: "Leuchte an/aus",
        onToggle: async (on) => {
          node.raw.enabled = on;
          await saveRoomTarget(node.nodeType);
          renderSidebarLeft();
          if (scope.kind === "smarthome" && scope.nodeType === node.nodeType && scope.index === node.index) {
            renderInspector();
          }
        },
      });
      card.onclick = () => {
        scope = { kind: "smarthome", nodeType: node.nodeType, index: node.index };
        renderAll();
      };
      devList.appendChild(card);
    }
  }

  // Tastaturfokus nach dem Neuaufbau zurückgeben
  const back = focused.orderKey
    ? `[data-order-key="${CSS.escape(focused.orderKey)}"]`
    : focused.groupName ? `[data-group-name="${CSS.escape(focused.groupName)}"]` : null;
  if (back) document.querySelector(`.sidebar-left ${back}`)?.focus({ preventScroll: true });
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

function renderHardwareInspector(body, prof) {
  setInspHead(tr("withoutLumen"), tr("offlineTitle"));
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
    "Diese Beleuchtung wird angezeigt, wenn Lumen nicht läuft (beim Booten, ohne App-Start oder nach dem Beenden). Mainboard, GPU, Lüfter und RAM speichern direkt im Controller.";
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
  ovHead.textContent = "Ausnahmen je Gerät";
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
    chkLbl.style.padding = "3px 8px";
    chkLbl.style.fontSize = "12px";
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

function renderRoomNodeInspector(body) {
  const node = getRoomNodes().find((n) => n.nodeType === scope.nodeType && n.index === scope.index);
  if (!node) {
    scope = { kind: "global" };
    renderInspector();
    return;
  }
  setInspHead(node.badge, node.label);

  const info = document.createElement("div");
  info.className = "hint-box";
  info.innerHTML = `<span class="mono">${escHtml(node.sub)}</span>`;
  body.appendChild(info);

  const enToggle = document.createElement("label");
  enToggle.className = "toggle-chip";
  const enChk = document.createElement("input");
  enChk.type = "checkbox";
  enChk.checked = node.enabled;
  enChk.onchange = async () => {
    node.raw.enabled = enChk.checked;
    await saveRoomTarget(node.nodeType);
    renderSidebarLeft();
  };
  enToggle.append(enChk, document.createTextNode("Mit Effekt synchronisieren (Aktiv)"));
  body.appendChild(enToggle);

  const prof = activeProfile();
  const grpField = document.createElement("div");
  grpField.className = "field";
  grpField.innerHTML = `<label><span>Gruppe / Zone</span></label>`;
  const grpSel = document.createElement("select");
  const optNone = document.createElement("option");
  optNone.value = "";
  optNone.textContent = "Keine (Global)";
  grpSel.appendChild(optNone);
  for (const g of Object.keys(prof.groups)) {
    const o = document.createElement("option");
    o.value = g;
    o.textContent = g;
    if ((node.raw.group || "") === g) o.selected = true;
    grpSel.appendChild(o);
  }
  grpSel.onchange = async () => {
    node.raw.group = grpSel.value;
    await saveRoomTarget(node.nodeType);
    renderSidebarLeft();
  };
  grpField.appendChild(grpSel);
  body.appendChild(grpField);

  const defaultBr = node.nodeType === "nanoleaf" ? 200 : 255;
  body.appendChild(
    buildSlider(
      "Separate Helligkeit",
      node.raw.brightness ?? defaultBr,
      0,
      255,
      1,
      (v) => `${Math.round((v / 255) * 100)}%`,
      async (v) => {
        node.raw.brightness = Math.round(v);
        await saveRoomTarget(node.nodeType);
      },
      defaultBr
    )
  );

  const nodeAnchorCur = getNodeAnchor(node);
  const posGroup = document.createElement("div");
  posGroup.className = "settings-group";
  posGroup.innerHTML = `<div class="settings-group-title">Position in der 2D-Ansicht</div>`;
  const anchorField = document.createElement("div");
  anchorField.className = "field";
  anchorField.innerHTML = `<label><span>Verankert an (wandert mit)</span></label>`;
  const anchorSel = document.createElement("select");
  for (const a of ["room", "pc", "screen"]) {
    const o = document.createElement("option");
    o.value = a;
    o.textContent = anchorLabel(a);
    if (a === nodeAnchorCur) o.selected = true;
    anchorSel.appendChild(o);
  }
  anchorSel.onchange = () => setNodeAnchor(node, anchorSel.value);
  anchorField.appendChild(anchorSel);
  posGroup.appendChild(anchorField);
  posGroup.appendChild(
    buildSlider(
      "X-Position (Links ↔ Rechts)",
      Math.round(node.sample_pos[0] * 100),
      0,
      100,
      1,
      (v) => `${Math.round(v)}%`,
      async (v) => {
        node.raw.sample_pos = [Number((v / 100).toFixed(3)), node.sample_pos[1]];
        await saveRoomTarget(node.nodeType);
        renderSidebarLeft();
      },
      50
    )
  );
  posGroup.appendChild(
    buildSlider(
      "Y-Position (Oben ↕ Unten)",
      Math.round(node.sample_pos[1] * 100),
      0,
      100,
      1,
      (v) => `${Math.round(v)}%`,
      async (v) => {
        node.raw.sample_pos = [node.sample_pos[0], Number((v / 100).toFixed(3))];
        await saveRoomTarget(node.nodeType);
        renderSidebarLeft();
      },
      50
    )
  );
  body.appendChild(posGroup);

  if (node.nodeType === "wled") {
    body.appendChild(
      buildSlider(
        "LED-Anzahl (WLED Strip)",
        node.raw.led_count || 60,
        1,
        300,
        1,
        (v) => `${Math.round(v)} LEDs`,
        async (v) => {
          node.raw.led_count = Math.round(v);
          await saveRoomTarget("wled");
          renderSidebarLeft();
        },
        60
      )
    );
  }

  const acts = document.createElement("div");
  acts.className = "action-row";
  const btnCenter = document.createElement("button");
  btnCenter.className = "btn btn-sm";
  btnCenter.textContent = "Zentrieren (50% / 50%)";
  btnCenter.onclick = async () => {
    node.raw.sample_pos = [0.5, 0.5];
    await saveRoomTarget(node.nodeType);
    renderAll();
  };
  const btnSettings = document.createElement("button");
  btnSettings.className = "btn btn-sm";
  btnSettings.textContent = node.nodeType === "nanoleaf" ? "Nanoleaf-Einstellungen" : "Smart-Home-Einstellungen";
  btnSettings.onclick = () => {
    settingsTab = node.nodeType === "nanoleaf" ? "nanoleaf" : "smarthome";
    openSettingsModal();
  };
  acts.append(btnCenter, btnSettings);
  body.appendChild(acts);

  const btnBack = document.createElement("button");
  btnBack.className = "btn btn-ghost";
  btnBack.textContent = "Zurück zu Global";
  btnBack.onclick = () => {
    scope = { kind: "global" };
    renderAll();
  };
  body.appendChild(btnBack);
}

let lastInspKey = "";

function setInspHead(kicker, name) {
  document.getElementById("inspector-kicker").textContent = kicker;
  const t = document.getElementById("inspector-title");
  t.textContent = name;
  t.title = name;
}

// Neu zeichnen, ohne die Scrollposition zu verlieren, solange dieselbe Auswahl offen ist
function renderInspector() {
  const body = document.getElementById("inspector-body");
  const key = [scope.kind, scope.name, scope.id, scope.nodeType, scope.index].join("|");
  const same = key === lastInspKey;
  const top = same ? body.scrollTop : 0;
  const openFolds = same ? new Set([...body.querySelectorAll("details[open]")].map((d) => d.dataset.fold)) : new Set();
  lastInspKey = key;
  renderInspectorContent();
  for (const d of body.querySelectorAll("details")) d.open = openFolds.has(d.dataset.fold);
  body.scrollTop = top;
  body.classList.remove("enter");
  if (!same) {
    void body.offsetWidth;
    body.classList.add("enter");
    if (scope.kind === "device") document.querySelector(".dev-card.selected")?.scrollIntoView({ block: "nearest" });
  }
  updateFxLive();
}

// Bühne oben im Inspector: Live-Farben, Effektname und (optional) Helligkeit
function buildHero(eff, sub, extra) {
  const meta = fxMeta(eff.effect);
  const el = document.createElement("div");
  el.className = "fx-hero";
  const live = document.createElement("div");
  live.className = "fx-live";
  live.id = "fx-live";
  live.dataset.fallback = effectCss(eff);
  live.style.background = live.dataset.fallback;
  const inner = document.createElement("div");
  inner.className = "fx-hero-body";
  inner.innerHTML = `<div><div class="fx-hero-name">${escHtml(meta.label)}</div><div class="fx-hero-sub">${escHtml(sub || meta.sub)}</div></div>`;
  if (extra) inner.appendChild(extra);
  el.append(live, inner);
  return el;
}

function buildGroupSelect(current, onPick, firstOptions) {
  const field = document.createElement("div");
  field.className = "field";
  field.innerHTML = `<label><span>${escHtml(tr("group"))}</span></label>`;
  const sel = document.createElement("select");
  for (const [val, lbl] of [...firstOptions, ...Object.keys(activeProfile().groups).map((g) => [g, g])]) {
    const o = document.createElement("option");
    o.value = val;
    o.textContent = lbl;
    if (val === current) o.selected = true;
    sel.appendChild(o);
  }
  sel.onchange = () => onPick(sel.value);
  field.appendChild(sel);
  return field;
}

function renderInspectorContent() {
  const body = document.getElementById("inspector-body");
  body.innerHTML = "";
  const prof = activeProfile();

  if (scope.kind === "hardware") {
    renderHardwareInspector(body, prof);
    return;
  }

  if (scope.kind === "smarthome") {
    renderRoomNodeInspector(body);
    return;
  }

  if (scope.kind === "leds") {
    const dev = devices.find((d) => d.id === scope.id);
    const indices = Array.from(scope.indices).sort((a, b) => a - b);
    setInspHead(dev.label, indices.length === 1 ? "1 LED" : `${indices.length} LEDs`);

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
        scheduleUndoSnapshot();
        store = await invoke("set_led_colors", { deviceId: dev.id, indices, color: hex });
      })
    );

    const ledActs = document.createElement("div");
    ledActs.className = "action-row";

    const btnAll = document.createElement("button");
    btnAll.className = "btn btn-sm";
    btnAll.textContent = "Alle LEDs wählen";
    btnAll.onclick = () => {
      scope = { kind: "leds", id: dev.id, indices: new Set(Array.from({ length: dev.led_count }, (_, i) => i)) };
      renderAll();
    };

    const btnCopy = document.createElement("button");
    btnCopy.className = "btn btn-sm";
    btnCopy.textContent = "Farbe kopieren";
    btnCopy.onclick = () => {
      copiedLedColor = currentHex;
      toast(`Farbe #${currentHex} kopiert`);
    };

    const btnPaste = document.createElement("button");
    btnPaste.className = "btn btn-sm";
    btnPaste.textContent = "Einfügen";
    btnPaste.disabled = !copiedLedColor;
    btnPaste.onclick = async () => {
      if (!copiedLedColor) return;
      pushUndoSnapshot(activeProfile());
      store = await invoke("set_led_colors", { deviceId: dev.id, indices, color: copiedLedColor });
      renderInspector();
    };
    ledActs.append(btnAll, btnCopy, btnPaste);
    body.appendChild(ledActs);

    const btnReset = document.createElement("button");
    btnReset.className = "btn";
    btnReset.textContent = "Ausgewählte LEDs zurück auf Effekt";
    btnReset.onclick = async () => {
      pushUndoSnapshot(activeProfile());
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

  if (scope.kind === "devices") {
    const ids = Array.from(selectedDeviceIds).filter((id) => devices.some((d) => d.id === id));
    if (ids.length <= 1) {
      scope = ids.length === 1 ? { kind: "device", id: ids[0] } : { kind: "global" };
      renderInspector();
      return;
    }
    setInspHead(tr("selection"), `${ids.length} ${tr("devices")}`);
    const names = ids.map((id) => devices.find((d) => d.id === id)?.label || id);
    const info = document.createElement("div");
    info.className = "hint-box";
    info.innerHTML = names.map(escHtml).join(" · ");
    body.appendChild(info);

    const enRow = document.createElement("div");
    enRow.className = "action-row";
    const mkBatchBtn = (lbl, enabledVal) => {
      const b = document.createElement("button");
      b.className = "btn btn-sm";
      b.textContent = lbl;
      b.onclick = async () => {
        pushUndoSnapshot(activeProfile());
        for (const id of ids) {
          store = await invoke("set_device_settings", { deviceId: id, enabled: enabledVal });
        }
        renderAll();
      };
      return b;
    };
    enRow.append(mkBatchBtn("Alle einschalten", true), mkBatchBtn("Alle ausschalten", false));
    body.appendChild(enRow);

    const avgBr = Math.round(ids.reduce((a, id) => a + deviceConfig(id).brightness, 0) / ids.length);
    body.appendChild(
      buildSlider("Helligkeit (Alle)", avgBr, 0, 255, 1, (v) => `${Math.round((v / 255) * 100)}%`, async (v) => {
        scheduleUndoSnapshot();
        const val = Math.round(v);
        for (const id of ids) {
          store = await invoke("set_device_settings", { deviceId: id, brightness: val });
        }
        renderSidebarLeft();
      }, 255)
    );

    const grpField = document.createElement("div");
    grpField.className = "field";
    grpField.innerHTML = `<label><span>Gruppe zuweisen (für alle)</span></label>`;
    const grpSel = document.createElement("select");
    const optChoose = document.createElement("option");
    optChoose.value = "__keep__";
    optChoose.textContent = "— Gruppe wählen —";
    grpSel.appendChild(optChoose);
    const optNone = document.createElement("option");
    optNone.value = "";
    optNone.textContent = "Keine (Global)";
    grpSel.appendChild(optNone);
    for (const g of Object.keys(prof.groups)) {
      const o = document.createElement("option");
      o.value = g;
      o.textContent = g;
      grpSel.appendChild(o);
    }
    grpSel.onchange = async () => {
      if (grpSel.value === "__keep__") return;
      pushUndoSnapshot(activeProfile());
      const targetGroup = grpSel.value;
      for (const id of ids) {
        store = await invoke("set_device_settings", { deviceId: id, group: targetGroup });
      }
      renderAll();
      toast(targetGroup ? `${ids.length} Geräte → Gruppe "${targetGroup}"` : `${ids.length} Geräte aus Gruppe entfernt`);
    };
    grpField.appendChild(grpSel);
    body.appendChild(grpField);

    const hint = document.createElement("div");
    hint.className = "hint-box";
    hint.textContent = "Tipp: Ziehe eines der markierten Geräte links direkt auf eine Gruppe, um alle gemeinsam zu verschieben.";
    body.appendChild(hint);

    const btnClear = document.createElement("button");
    btnClear.className = "btn btn-ghost";
    btnClear.textContent = "Auswahl aufheben";
    btnClear.onclick = () => {
      selectedDeviceIds.clear();
      scope = { kind: "global" };
      renderAll();
    };
    body.appendChild(btnClear);
    return;
  }

  let eff;
  let onSaveEffect;
  const tail = [];

  if (scope.kind === "global") {
    setInspHead(tr("allDevices"), "Global");
    eff = { ...prof.global };
    onSaveEffect = async (next) => {
      store = await invoke("set_global_effect", { effect: next });
    };
  } else if (scope.kind === "group") {
    setInspHead(tr("group"), scope.name);
    eff = { ...(prof.groups[scope.name] || prof.global) };
    onSaveEffect = async (next) => {
      store = await invoke("set_group_effect", { group: scope.name, effect: next });
    };

    const audioExclToggle = document.createElement("label");
    audioExclToggle.className = "toggle-chip";
    const audioExclChk = document.createElement("input");
    audioExclChk.type = "checkbox";
    audioExclChk.checked = (prof.audio_excluded_groups || []).includes(scope.name);
    audioExclChk.onchange = async () => {
      store = await invoke("set_group_audio_excluded", { group: scope.name, excluded: audioExclChk.checked });
      renderSidebarLeft();
    };
    audioExclToggle.append(audioExclChk, document.createTextNode("Vom Audio-Visualizer ausklammern"));
    tail.push(audioExclToggle);
  } else {
    const dev = devices.find((d) => d.id === scope.id);
    const dcfg = deviceConfig(dev.id);
    setInspHead(tr("device"), dev.label);

    const srcName = dcfg.group && prof.groups[dcfg.group] ? dcfg.group : "Global";
    const inherited = srcName === "Global" ? prof.global : prof.groups[srcName];

    const srcCard = document.createElement("div");
    srcCard.className = "field";
    srcCard.innerHTML = `<span class="field-label">${escHtml(tr("source"))}</span>`;
    srcCard.appendChild(
      buildSegmented(
        [
          ["inherit", `<span style="overflow:hidden;text-overflow:ellipsis">${escHtml(`${tr("inheritFrom")} „${srcName}“`)}</span>`],
          ["own", escHtml(tr("ownEffect"))],
        ],
        dcfg.override_effect ? "own" : "inherit",
        async (val) => {
          pushUndoSnapshot(activeProfile());
          const ov = val === "own" ? structuredClone(inherited) : null;
          store = await invoke("set_device_settings", { deviceId: dev.id, overrideEffect: ov, clearOverride: ov === null });
          renderAll();
        }
      )
    );
    body.appendChild(srcCard);

    body.appendChild(
      buildGroupSelect(dcfg.group || "", async (g) => {
        pushUndoSnapshot(activeProfile());
        store = await invoke("set_device_settings", { deviceId: dev.id, group: g });
        renderAll();
      }, [["", "Keine (Global)"]])
    );

    const devQuick = document.createElement("div");
    devQuick.className = "action-row";
    if (dev.led_count > 1) {
      const btnSelAll = document.createElement("button");
      btnSelAll.className = "btn btn-sm";
      btnSelAll.textContent = `Alle ${dev.led_count} LEDs wählen`;
      btnSelAll.onclick = () => {
        scope = { kind: "leds", id: dev.id, indices: new Set(Array.from({ length: dev.led_count }, (_, i) => i)) };
        renderAll();
      };
      devQuick.appendChild(btnSelAll);
    }

    const ovKeys = Object.keys(dcfg.led_overrides || {});
    if (ovKeys.length > 0) {
      const clearLeds = document.createElement("button");
      clearLeds.className = "btn btn-sm";
      clearLeds.textContent = ovKeys.length === 1 ? "1 LED-Farbe zurücksetzen" : `${ovKeys.length} LED-Farben zurücksetzen`;
      clearLeds.onclick = async () => {
        pushUndoSnapshot(activeProfile());
        store = await invoke("clear_all_led_overrides", { deviceId: dev.id });
        renderInspector();
      };
      devQuick.appendChild(clearLeds);
    }

    // Farbkalibrierung (Gamma + Weißabgleich): selten gebraucht, daher eingeklappt
    const fold = document.createElement("details");
    fold.className = "fold";
    fold.dataset.fold = "calibration";
    fold.innerHTML = `<summary>${escHtml(tr("calibration"))}</summary>`;
    const calGroup = document.createElement("div");
    calGroup.className = "fold-body";
    fold.appendChild(calGroup);
    calGroup.appendChild(
      buildSlider("Gamma", dcfg.gamma ?? 1.0, 0.5, 2.6, 0.05, (v) => v.toFixed(2), async (v) => {
        scheduleUndoSnapshot();
        store = await invoke("set_device_settings", { deviceId: dev.id, gamma: v });
      }, 1.0)
    );
    const wb = dcfg.white_balance || [255, 255, 255];
    const wbField = document.createElement("div");
    wbField.className = "field";
    wbField.innerHTML = `<label><span>Weißabgleich (R / G / B)</span><button class="btn btn-xs" id="wb-reset">Zurücksetzen</button></label>`;
    const wbRow = document.createElement("div");
    wbRow.className = "action-row";
    [0, 1, 2].forEach((ch) => {
      const inp = document.createElement("input");
      inp.type = "range";
      inp.min = 80;
      inp.max = 255;
      inp.value = wb[ch];
      inp.style.flex = "1 1 60px";
      inp.style.width = "60px";
      inp.className = ["wb-r", "wb-g", "wb-b"][ch];
      inp.title = ["Rot", "Grün", "Blau"][ch];
      inp.oninput = () => {
        wb[ch] = Number(inp.value);
        scheduleUndoSnapshot();
        invoke("set_device_settings", { deviceId: dev.id, whiteBalance: [...wb] }).then((s) => (store = s));
      };
      wbRow.appendChild(inp);
    });
    wbField.appendChild(wbRow);
    wbField.querySelector("#wb-reset").onclick = async () => {
      pushUndoSnapshot(activeProfile());
      store = await invoke("set_device_settings", { deviceId: dev.id, gamma: 1.0, whiteBalance: [255, 255, 255] });
      renderInspector();
    };
    calGroup.appendChild(wbField);

    if (!dcfg.override_effect) {
      const btnSrc = document.createElement("button");
      btnSrc.className = "btn btn-sm";
      btnSrc.textContent = `${tr("editSource")} ${srcName}`;
      btnSrc.onclick = () => {
        selectedDeviceIds.clear();
        scope = srcName === "Global" ? { kind: "global" } : { kind: "group", name: srcName };
        renderAll();
      };
      body.appendChild(buildHero(inherited, `${tr("inheritFrom")} „${srcName}“`, btnSrc));
      if (devQuick.children.length) body.appendChild(devQuick);
      body.appendChild(fold);
      return;
    }
    if (devQuick.children.length) tail.push(devQuick);
    tail.push(fold);

    eff = { ...dcfg.override_effect };
    onSaveEffect = async (next) => {
      store = await invoke("set_device_settings", { deviceId: dev.id, overrideEffect: next });
    };
  }

  const effMeta = fxMeta(eff.effect);

  // Helligkeit steht direkt unter dem laufenden Effekt
  body.appendChild(
    buildHero(eff, null, eff.effect === "off" ? null : buildSlider(tr("brightness"), eff.brightness, 0, 255, 1, (v) => `${Math.round((v / 255) * 100)}%`, async (v) => {
      scheduleUndoSnapshot();
      eff.brightness = Math.round(v);
      await onSaveEffect(eff);
    }))
  );

  if (eff.effect === "gradient") {
    body.appendChild(
      buildGradientEditor(eff.gradient_stops || ["00E5FF", "7B2CBF", "FF0080"], async (stops) => {
        scheduleUndoSnapshot();
        eff.gradient_stops = stops;
        await onSaveEffect(eff);
      })
    );
  } else if (effMeta.color) {
    body.appendChild(
      buildColorField(eff.color || "00E5FF", prof.swatches, async (hex) => {
        scheduleUndoSnapshot();
        eff.color = hex;
        await onSaveEffect(eff);
      })
    );
  }

  if (effMeta.speed) {
    body.appendChild(
      buildSlider(tr("speed"), eff.speed, 0.05, 1.5, 0.05, (v) => `${v.toFixed(2)}×`, async (v) => {
        scheduleUndoSnapshot();
        eff.speed = v;
        await onSaveEffect(eff);
      }, 0.3)
    );
  }

  // Richtung: bei einfarbig/aus ohne Wirkung
  if (eff.effect !== "static" && eff.effect !== "off") {
    const dirField = document.createElement("div");
    dirField.className = "field";
    dirField.innerHTML = `<span class="field-label">${escHtml(tr("direction"))}</span>`;
    dirField.appendChild(
      buildSegmented(
        [
          ["forward", icon(ICONS.right), tr("dirForward")],
          ["backward", icon(ICONS.left), tr("dirBackward")],
          ["vertical", icon(ICONS.up), tr("dirVertical")],
        ],
        eff.direction || "forward",
        async (val) => {
          scheduleUndoSnapshot();
          eff.direction = val;
          await onSaveEffect(eff);
        }
      )
    );
    body.appendChild(dirField);
  }

  // Szenen (für Global & Gruppen)
  if (scope.kind === "global" || scope.kind === "group") {
    const scField = document.createElement("div");
    scField.className = "field";
    scField.innerHTML = `<span class="field-label">${escHtml(tr("scenes"))}</span>`;
    const scGrid = document.createElement("div");
    scGrid.className = "scene-grid";
    const stopsKey = (s) => (s || []).join().toUpperCase();
    for (const sc of SCENES) {
      const on = sc.cfg.effect === eff.effect &&
        (sc.cfg.effect === "off" || (sc.cfg.color === (eff.color || "").toUpperCase() && stopsKey(sc.cfg.gradient_stops) === stopsKey(eff.gradient_stops)));
      const card = document.createElement("button");
      card.type = "button";
      card.className = "scene-card" + (on ? " selected" : "");
      card.innerHTML = `<span class="scene-swatch" style="background:${sc.grad}"></span><span class="scene-name">${escHtml(sc.label)}</span>`;
      card.onclick = async () => {
        pushUndoSnapshot(activeProfile());
        Object.assign(eff, structuredClone(sc.cfg));
        await onSaveEffect(eff);
        renderSidebarLeft();
        renderInspector();
        toast(`Szene "${sc.label}" aktiviert`);
      };
      scGrid.appendChild(card);
    }
    scField.appendChild(scGrid);
    body.appendChild(scField);
  }

  // Effekte nach Kategorie
  const cats = document.createElement("div");
  cats.className = "fx-cats";
  for (const [catKey, ids] of FX_CATEGORIES) {
    const list = ids.map((id) => EFFECTS.find((e) => e.id === id)).filter(Boolean);
    if (!list.length) continue;
    const field = document.createElement("div");
    field.className = "field";
    field.innerHTML = `<span class="field-label">${escHtml(tr(catKey))}</span>`;
    const grid = document.createElement("div");
    grid.className = "effect-grid";
    if (list.length === 2 || list.length === 4) grid.style.gridTemplateColumns = `repeat(${list.length}, 1fr)`;
    for (const e of list) {
      const tile = document.createElement("button");
      tile.type = "button";
      tile.className = "effect-tile" + (e.id === eff.effect ? " selected" : "") +
        (/^(breathe|reactive|audio_pulse)$/.test(e.id) ? " pulses" : /^(static|off)$/.test(e.id) ? "" : " moves");
      tile.dataset.fx = e.id;
      tile.title = `${e.label} · ${e.sub}`;
      tile.setAttribute("aria-pressed", String(e.id === eff.effect));
      const css = e.id === eff.effect ? effectCss(eff) : e.grad;
      tile.innerHTML = `<span class="effect-mini" style="background-image:${css.startsWith("#") ? `linear-gradient(${css},${css})` : css}"></span><span class="effect-tile-name">${escHtml(e.label)}</span>`;
      tile.onclick = async () => {
        if (eff.effect === e.id) return;
        const y = tile.getBoundingClientRect().top;
        pushUndoSnapshot(activeProfile());
        eff.effect = e.id;
        await onSaveEffect(eff);
        renderSidebarLeft();
        renderInspector();
        // Die Regler darüber ändern sich je Effekt: Kachel unter dem Mauszeiger halten
        const next = body.querySelector(`[data-fx="${e.id}"]`);
        if (next) {
          body.scrollTop += next.getBoundingClientRect().top - y;
          next.focus({ preventScroll: true });
        }
      };
      grid.appendChild(tile);
    }
    field.appendChild(grid);
    cats.appendChild(field);
  }
  body.appendChild(cats);

  // Compositor Overlay-Ebene
  const ov = eff.overlay || { enabled: false, effect: "comet", color: "FFFFFF", speed: 0.35, direction: "forward", blend_mode: "add", opacity: 0.6 };
  const ovCard = document.createElement("div");
  ovCard.className = "settings-group";
  const ovHead = document.createElement("label");
  ovHead.className = "settings-row";
  ovHead.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">Zweite Ebene</span><span class="settings-row-desc">Mischt einen weiteren Effekt darüber</span></div>`;
  const ovChk = document.createElement("input");
  ovChk.type = "checkbox";
  ovChk.checked = !!ov.enabled;
  ovChk.onchange = async () => {
    pushUndoSnapshot(activeProfile());
    ov.enabled = ovChk.checked;
    eff.overlay = ov;
    await onSaveEffect(eff);
    renderInspector();
  };
  ovHead.appendChild(ovChk);
  ovCard.appendChild(ovHead);

  if (ov.enabled) {
    const ovEffSel = document.createElement("select");
    for (const e of EFFECTS.filter((x) => x.id !== "off")) {
      const opt = document.createElement("option");
      opt.value = e.id;
      opt.textContent = e.label;
      if (e.id === ov.effect) opt.selected = true;
      ovEffSel.appendChild(opt);
    }
    ovEffSel.onchange = async () => {
      ov.effect = ovEffSel.value;
      eff.overlay = ov;
      await onSaveEffect(eff);
    };
    ovCard.appendChild(ovEffSel);

    const ovBlendSel = document.createElement("select");
    for (const [m, lbl] of [["add", "Mischen: Additiv (Leuchten)"], ["alpha", "Mischen: Alpha-Überblendung"], ["mask", "Mischen: Maskieren"], ["normal", "Mischen: Normal"]]) {
      const opt = document.createElement("option");
      opt.value = m;
      opt.textContent = lbl;
      if (m === ov.blend_mode) opt.selected = true;
      ovBlendSel.appendChild(opt);
    }
    ovBlendSel.onchange = async () => {
      ov.blend_mode = ovBlendSel.value;
      eff.overlay = ov;
      await onSaveEffect(eff);
    };
    ovCard.appendChild(ovBlendSel);

    ovCard.appendChild(
      buildColorField(ov.color || "FFFFFF", prof.swatches, async (hex) => {
        ov.color = hex;
        eff.overlay = ov;
        await onSaveEffect(eff);
      })
    );
    ovCard.appendChild(
      buildSlider("Deckkraft der zweiten Ebene", ov.opacity ?? 0.6, 0.05, 1.0, 0.05, (v) => `${Math.round(v * 100)}%`, async (v) => {
        ov.opacity = v;
        eff.overlay = ov;
        await onSaveEffect(eff);
      }, 0.6)
    );
    ovCard.appendChild(
      buildSlider("Tempo der zweiten Ebene", ov.speed ?? 0.35, 0.05, 1.5, 0.05, (v) => `${v.toFixed(2)}×`, async (v) => {
        ov.speed = v;
        eff.overlay = ov;
        await onSaveEffect(eff);
      }, 0.35)
    );
  }
  body.appendChild(ovCard);
  body.append(...tail);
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
    wrapEl.querySelectorAll(".swatch").forEach((el) => {
      el.classList.toggle("active", el.title.slice(1).toUpperCase() === clean);
    });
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
    const b = document.createElement("button");
    b.type = "button";
    b.setAttribute("aria-label", `Farbe #${sw}`);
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

function buildGradientEditor(initialStops, onChange) {
  let stops = initialStops && initialStops.length >= 2 ? [...initialStops] : ["00E5FF", "7B2CBF", "FF0080"];
  const el = document.createElement("div");
  el.className = "field";

  const head = document.createElement("label");
  head.innerHTML = `<span>Farbverlauf</span>`;
  const addBtn = document.createElement("button");
  addBtn.className = "btn btn-xs";
  addBtn.textContent = "+ Farbe";
  head.appendChild(addBtn);

  const bar = document.createElement("div");
  bar.className = "grad-bar";
  const row = document.createElement("div");
  row.className = "grad-stops";

  const sync = (commit) => {
    bar.style.background = `linear-gradient(90deg, ${stops.map((s) => "#" + s).join(", ")})`;
    row.innerHTML = "";
    stops.forEach((hex, idx) => {
      const chip = document.createElement("div");
      chip.className = "grad-stop-chip";
      const inp = document.createElement("input");
      inp.type = "color";
      inp.value = "#" + hex;
      inp.oninput = () => {
        stops[idx] = inp.value.replace("#", "").toUpperCase();
        bar.style.background = `linear-gradient(90deg, ${stops.map((s) => "#" + s).join(", ")})`;
        onChange([...stops]);
      };
      chip.appendChild(inp);
      if (stops.length > 2) {
        const del = document.createElement("button");
        del.className = "grad-stop-del";
        del.textContent = "×";
        del.setAttribute("aria-label", "Farbstopp entfernen");
        del.onclick = () => {
          stops.splice(idx, 1);
          sync(true);
        };
        chip.appendChild(del);
      }
      row.appendChild(chip);
    });
    if (commit) onChange([...stops]);
  };

  addBtn.onclick = () => {
    if (stops.length >= 6) return toast("Maximal 6 Verlaufs-Stopps", "err");
    stops.push("FFFFFF");
    sync(true);
  };

  el.append(head, bar, row);
  sync(false);
  return el;
}

function buildSlider(label, value, min, max, step, fmt, onCommit, defaultVal = null) {
  const el = document.createElement("div");
  el.className = "field";
  const lbl = document.createElement("label");
  const valSpan = document.createElement("span");
  valSpan.className = "mono";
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
  if (defaultVal !== null) {
    rng.ondblclick = () => {
      rng.value = defaultVal;
      valSpan.textContent = fmt(defaultVal);
      onCommit(defaultVal);
    };
  }

  el.append(lbl, rng);
  return el;
}

function getModules() {
  return Object.assign(
    { smarthome: true, h150i_cooling: true, nanoleaf: true, openrgb_bridge: true, wasm_plugins: false, forge: false, local_api: false, chroma_emulator: false, gamesense_emulator: false, cs2_gsi: false },
    store?.modules || {}
  );
}

let appVersion = "";

let fanTab = "cooling";
let fanMode = false;

function renderFanModal() {
  const saved = settingsTab;
  settingsTab = fanTab;
  fanMode = true;
  try {
    renderSettingsModal();
  } finally {
    fanTab = settingsTab;
    settingsTab = saved;
    fanMode = false;
  }
}

function fanModalOpen() {
  return !document.getElementById("fan-modal").classList.contains("hidden");
}

function startBoardFanPolling() {
  const tick = async () => {
    const prev = !!boardFans;
    boardFans = await invoke("get_board_fans").catch(() => null);
    if (fanModalOpen()) {
      if (prev !== !!boardFans) {
        renderFanModal();
        return;
      }
    } else if (prev !== !!boardFans && !document.getElementById("settings-modal").classList.contains("hidden")) {
      renderSettingsModal();
    }
    const body = document.getElementById("fan-body");
    if (boardFans && fanModalOpen() && fanTab === "boardfans") {
      boardFans.fans.forEach((f, i) => {
        const r = body.querySelector(`[data-bf-rpm="${i}"]`);
        if (r) r.textContent = f.rpm == null ? "–" : `${f.rpm} U/min`;
        const d = body.querySelector(`[data-bf-duty="${i}"]`);
        if (d) d.textContent = f.duty_pct == null ? "–" : `${f.duty_pct} %`;
      });
      boardFans.temps.forEach((t, i) => {
        const e = body.querySelector(`[data-bf-temp="${i}"]`);
        if (e) e.textContent = t == null ? "–" : `${t.toFixed(0)} °C`;
      });
    }
  };
  tick();
  setInterval(tick, 2000);
  setTimeout(tick, 5000);
}
function renderSettingsModal() {
  if (!store) return;
  const fm = fanMode;
  const rerender = () => (fm ? renderFanModal() : renderSettingsModal());
  const tabsEl = document.getElementById(fm ? "fan-tabs" : "settings-tabs");
  const body = document.getElementById(fm ? "fan-body" : "settings-body");
  tabsEl.innerHTML = "";
  body.innerHTML = "";

  const mods = getModules();
  const availTabs = fm
    ? []
    : [
        ["general", "Allgemein"],
        ["modules", "Module"],
        ["automation", "Automatisierung"],
      ];
  // Hardware-Reiter nur zeigen, wenn die Hardware verbunden ist oder schon einmal verbunden war
  const hasHw = (id) => devices.some((d) => d.hw_id === id);
  if (fm) {
    if (mods.h150i_cooling && hasHw("aio")) availTabs.push(["cooling", "H150i: Lüfter & Pumpe"]);
    if (boardFans) availTabs.push(["boardfans", "Mainboard-Lüfter"]);
  } else {
    if (mods.smarthome) availTabs.push(["smarthome", "Smart Home"]);
    if (mods.nanoleaf) availTabs.push(["nanoleaf", "Nanoleaf"]);
    if (mods.openrgb_bridge || mods.wasm_plugins || mods.forge) availTabs.push(["plugins", "Plugins & Build-Generator"]);
    availTabs.push(["about", "Über"]);
  }

  if (fm && !availTabs.length) {
    body.innerHTML = `<div class="hint-box">Keine steuerbaren Lüfter gefunden. Die H150i oder ein unterstützter Mainboard-Chip (ITE, via PawnIO) muss erkannt sein.</div>`;
    return;
  }
  if (!availTabs.some(([id]) => id === settingsTab)) settingsTab = fm ? availTabs[0][0] : "general";

  for (const [id, label] of availTabs) {
    const btn = document.createElement("button");
    btn.className = "tab-btn" + (settingsTab === id ? " active" : "");
    btn.innerHTML = `${ICONS[id] ? icon(ICONS[id]) : ""}<span>${escHtml(label)}</span>`;
    btn.onclick = async () => {
      if (fm) fanTab = id; else settingsTab = id;
      if (id === "cooling") {
        aioTelemetry = await invoke("get_aio_telemetry").catch(() => null);
      } else if (id === "plugins" && mods.wasm_plugins) {
        pluginsList = await invoke("list_plugins_cmd").catch(() => []);
      }
      rerender();
    };
    tabsEl.appendChild(btn);
  }

  const prof = activeProfile();
  const hw = structuredClone(store.hardware || {
    apply_on_exit: true,
    global: { mode: "static", color: "006EFF", speed: 1, brightness: 120 },
    overrides: {},
  });

  if (settingsTab === "general") {
    const sysGroup = document.createElement("div");
    sysGroup.className = "settings-group";
    sysGroup.innerHTML = `<div class="settings-group-title">System &amp; Verhalten</div>`;

    const mkToggle = (title, desc, checked, onChange) => {
      const row = document.createElement("label");
      row.className = "settings-row";
      row.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">${title}</span><span class="settings-row-desc">${desc}</span></div>`;
      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = checked;
      chk.onchange = () => onChange(chk);
      row.appendChild(chk);
      return row;
    };

    const autoRow = mkToggle("Autostart", "Lumen beim Windows-Start minimiert im Tray ausführen", autostartEnabled, async (chk) => {
      const want = chk.checked;
      chk.disabled = true;
      try {
        autostartEnabled = await invoke("set_autostart", { enabled: want });
        chk.checked = autostartEnabled;
      } catch (err) {
        chk.checked = autostartEnabled;
        toast("Autostart konnte nicht geändert werden (Adminrechte nötig): " + err, "err");
      } finally {
        chk.disabled = false;
      }
    });
    const autoInp = autoRow.querySelector("input");
    if (autoInp) autoInp.id = "chk-autostart";
    sysGroup.appendChild(autoRow);

    sysGroup.appendChild(
      mkToggle("Hardware-Beleuchtung beim Beenden", "Offline-Beleuchtung aktivieren, statt beim Beenden alle LEDs auszuschalten", hw.apply_on_exit, async (chk) => {
        hw.apply_on_exit = chk.checked;
        store = await invoke("set_hardware_settings", { hardware: hw });
        if (scope.kind === "hardware") renderInspector();
      })
    );

    sysGroup.appendChild(
      mkToggle("Neue Hardware automatisch testen", "Führt beim Erkennen neuer Geräte automatisch einen kurzen R/G/B/Weiß-Test aus", hw.auto_test_new_hardware !== false, async (chk) => {
        hw.auto_test_new_hardware = chk.checked;
        store = await invoke("set_hardware_settings", { hardware: hw });
      })
    );
    body.appendChild(sysGroup);

    const audioGroup = document.createElement("div");
    audioGroup.className = "settings-group";
    audioGroup.innerHTML = `<div class="settings-group-title">Auto-Audio (aktives Profil: ${escHtml(prof.name)})</div>`;
    audioGroup.appendChild(
      mkToggle("Auto-Audio aktivieren", "Schaltet bei Musikwiedergabe automatisch auf den Audio-Visualizer", prof.auto_audio, async (chk) => {
        const cur = activeProfile();
        store = await invoke("set_audio_settings", { autoAudio: chk.checked, player: cur.player, stopDelay: cur.stop_delay });
      })
    );

    const playerField = document.createElement("div");
    playerField.className = "field";
    playerField.innerHTML = `<label><span>Audio-Erkennung (Prozesse oder * für alle)</span></label>`;
    const playerInp = document.createElement("input");
    playerInp.className = "input";
    playerInp.placeholder = "Spotify.exe, vlc.exe oder *";
    playerInp.value = prof.player;
    playerInp.onchange = async () => {
      const cur = activeProfile();
      store = await invoke("set_audio_settings", { autoAudio: cur.auto_audio, player: playerInp.value, stopDelay: cur.stop_delay });
    };
    playerField.appendChild(playerInp);
    audioGroup.appendChild(playerField);

    audioGroup.appendChild(
      buildSlider("Audio-Nachlauf", prof.stop_delay, 1, 30, 1, (v) => `${Math.round(v)} s`, async (v) => {
        const cur = activeProfile();
        store = await invoke("set_audio_settings", { autoAudio: cur.auto_audio, player: cur.player, stopDelay: Math.round(v) });
      })
    );

    const modeField = document.createElement("div");
    modeField.className = "field";
    modeField.innerHTML = `<label><span>Audio-Visualizer Modus</span></label>`;
    const modeSel = document.createElement("select");
    for (const [val, lbl] of [["audio", "Spektrum-Welle (Standard)"], ["audio_pulse", "Bass-Pulse"], ["audio_vu", "VU-Pegel (Balken)"]]) {
      const opt = document.createElement("option");
      opt.value = val;
      opt.textContent = lbl;
      if ((prof.audio_mode || "audio") === val) opt.selected = true;
      modeSel.appendChild(opt);
    }
    modeSel.onchange = async () => {
      const cur = activeProfile();
      store = await invoke("set_audio_settings", { autoAudio: cur.auto_audio, player: cur.player, stopDelay: cur.stop_delay, audioMode: modeSel.value });
    };
    modeField.appendChild(modeSel);
    audioGroup.appendChild(modeField);

    audioGroup.appendChild(
      buildSlider("Audio-Empfindlichkeit", prof.audio_gain ?? 1.0, 0.3, 2.5, 0.05, (v) => `${v.toFixed(2)}×`, async (v) => {
        const cur = activeProfile();
        store = await invoke("set_audio_settings", { autoAudio: cur.auto_audio, player: cur.player, stopDelay: cur.stop_delay, audioGain: v });
      }, 1.0)
    );
    const groupKeys = Object.keys(prof.groups || {});
    if (groupKeys.length > 0) {
      const exclField = document.createElement("div");
      exclField.className = "field";
      exclField.innerHTML = `<label><span>Gruppen vom Audio-Visualizer ausklammern</span></label>`;
      const list = document.createElement("div");
      list.className = "action-row";
      for (const gk of groupKeys) {
        const chip = document.createElement("label");
        chip.className = "toggle-chip";
        const chk = document.createElement("input");
        chk.type = "checkbox";
        chk.checked = (prof.audio_excluded_groups || []).includes(gk);
        chk.onchange = async () => {
          store = await invoke("set_group_audio_excluded", { group: gk, excluded: chk.checked });
          renderAll();
        };
        chip.append(chk, document.createTextNode(gk));
        list.appendChild(chip);
      }
      exclField.appendChild(list);
      audioGroup.appendChild(exclField);
    }
    body.appendChild(audioGroup);

    const viewGroup = document.createElement("div");
    viewGroup.className = "settings-group";
    viewGroup.innerHTML = `<div class="settings-group-title">Werkzeuge &amp; Zurücksetzen</div>`;
    const actions = document.createElement("div");
    actions.className = "settings-actions-row";
    const mkBtn = (txt, fn) => {
      const b = document.createElement("button");
      b.className = "btn";
      b.textContent = txt;
      b.onclick = fn;
      return b;
    };
    actions.append(
      mkBtn("Canvas-Layout zurücksetzen", async () => { store = await invoke("reset_canvas_layout"); renderAll(); }),
      mkBtn("Alle Einzel-LEDs löschen", async () => { store = await invoke("clear_all_led_overrides", { deviceId: null }); renderAll(); }),
      mkBtn("Benachrichtigungs-Puls testen", () => invoke("trigger_notify", { color: "00E5FF", durationMs: 700 })),
      mkBtn("Hardware erkennen & testen", () => { closeSettingsModal(); openDiscoveryModal(); }),
      mkBtn("hardware.json exportieren", async () => {
        try { toast(`Gespeichert: ${await invoke("export_hardware_layout")}`); } catch (e) { toast(String(e), "err"); }
      }),
      mkBtn("Einführungstour starten", () => { closeSettingsModal(); openOnboarding(0); })
    );
    const langWrap = document.createElement("label");
    langWrap.className = "field-inline";
        langWrap.innerHTML = `<span class="settings-row-title">Sprache / Language</span>`;
    const langSel = document.createElement("select");
    for (const [lv, ll] of [["de", "Deutsch"], ["en", "English"]]) {
      const o = document.createElement("option");
      o.value = lv; o.textContent = ll;
      if (uiLang === lv) o.selected = true;
      langSel.appendChild(o);
    }
    langSel.onchange = () => {
      uiLang = langSel.value;
      localStorage.setItem("lumen.lang", uiLang);
      applyLanguage();
      renderAll();
    };
    langWrap.appendChild(langSel);
    viewGroup.append(actions, langWrap);
    body.appendChild(viewGroup);
  } else if (settingsTab === "about") {
    const mkRow = (title, desc, control) => {
      const row = document.createElement("div");
      row.className = "settings-row";
      row.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">${title}</span><span class="settings-row-desc">${desc}</span></div>`;
      if (control) row.appendChild(control);
      return row;
    };
    const mkLink = (txt, url) => {
      const b = document.createElement("button");
      b.className = "btn btn-xs";
      b.textContent = txt;
      b.onclick = () => invoke("open_external_url", { url }).catch((e) => toast(String(e), "err"));
      return b;
    };
    const hero = document.createElement("div");
    hero.className = "about-hero";
    hero.innerHTML = `<img src="logo.png" alt="" class="about-logo" /><img src="wordmark.png" alt="Lumen" class="about-wordmark" />`;
    body.appendChild(hero);
    const infoGroup = document.createElement("div");
    infoGroup.className = "settings-group";
    infoGroup.innerHTML = `<div class="settings-group-title">Über Lumen</div>`;
    infoGroup.appendChild(mkRow("Installierte Version", "Open-Source RGB- &amp; Hardware-Steuerung (Rust + Tauri)", Object.assign(document.createElement("span"), { className: "mono", textContent: `v${appVersion || "?"}` })));
    infoGroup.appendChild(mkRow("Lizenz", "Open Source (siehe Repository)"));
    infoGroup.appendChild(mkRow("Projektseite", "Quellcode, Releases &amp; Fehlermeldungen", mkLink("GitHub öffnen", "https://github.com/napium/Lumen")));
    infoGroup.appendChild(mkRow("Neueste Version", "Alle Releases mit Changelog", mkLink("Releases öffnen", "https://github.com/napium/Lumen/releases")));
    body.appendChild(infoGroup);

    const upd = { auto_check: true, interval_days: 7, last_check_unix: 0, ...(store.updates || {}) };
    const updGroup = document.createElement("div");
    updGroup.className = "settings-group";
    updGroup.innerHTML = `<div class="settings-group-title">Updates</div>`;
    const autoChk = document.createElement("input");
    autoChk.type = "checkbox";
    autoChk.checked = upd.auto_check;
    autoChk.onchange = async () => {
      store = await invoke("set_update_settings", { updates: { ...store.updates, auto_check: autoChk.checked } });
    };
    const autoRowU = mkRow("Automatisch nach Updates suchen", "Fragt bei einer neuen Version, ob aktualisiert werden soll", autoChk);
    autoRowU.style.cursor = "pointer";
    updGroup.appendChild(autoRowU);
    const intSel = document.createElement("select");
    const intervals = [[1, "Täglich"], [7, "Wöchentlich"], [14, "Alle 2 Wochen"], [30, "Monatlich"]];
    if (!intervals.some(([d]) => d === upd.interval_days)) intervals.push([upd.interval_days, `Alle ${upd.interval_days} Tage`]);
    for (const [d, label] of intervals) {
      const o = document.createElement("option");
      o.value = d;
      o.textContent = label;
      intSel.appendChild(o);
    }
    intSel.value = String(upd.interval_days);
    intSel.onchange = async () => {
      store = await invoke("set_update_settings", { updates: { ...store.updates, interval_days: Number(intSel.value) } });
    };
    updGroup.appendChild(mkRow("Prüf-Intervall", "Wie oft automatisch gesucht wird (Standard: wöchentlich)", intSel));
    const manBtn = document.createElement("button");
    manBtn.className = "btn btn-xs";
    manBtn.textContent = "Nach Updates suchen";
    manBtn.onclick = async () => {
      manBtn.disabled = true;
      try { await checkUpdates(true); } finally { manBtn.disabled = false; }
    };
    updGroup.appendChild(mkRow("Manuell prüfen", "Sucht sofort nach einer neuen Version", manBtn));
    body.appendChild(updGroup);
  } else if (settingsTab === "modules") {
    const grp = document.createElement("div");
    grp.className = "settings-group";
    grp.innerHTML = `<div class="settings-group-title">Optionale Module ein- &amp; ausschalten</div><div class="settings-row-desc">Deaktivierte Module verbrauchen keine Ressourcen und werden in den Einstellungen ausgeblendet.</div>`;
    const items = [
      ["smarthome", "Smart Home & Raumlicht", "Home Assistant (Yeelight Stripes & Leuchten), Yeelight LAN TCP und WLED DDP"],
      ["h150i_cooling", "H150i Kühlung & Lüfterkurven", "Pumpenmodus und Lüfter-Temperaturkurven. Der Reiter erscheint nur, wenn eine H150i verbunden ist oder war"],
      ["nanoleaf", "Nanoleaf Direktsteuerung", "Steuerung von Nanoleaf Panels ohne Home Assistant per WLAN (OpenAPI + UDP v2)"],
      ["openrgb_bridge", "OpenRGB SDK Bridge", "Bindet Drittanbieter-Hardware über einen laufenden OpenRGB SDK-Server ein"],
      ["wasm_plugins", "WASM & HID-JSON Plugins", "Lädt eigene Effekte (.wasm) und Geräte (.rgbplugin.json) aus plugins/"],
      ["forge", "Custom-Build-Generator", "Hardware-Scanner und Export für eigene, vorkonfigurierte Lumen-Builds"],
      ["local_api", "Lokale HTTP-API (Port 27182)", "Steuerung per Stream Deck, Home Assistant oder Skript über 127.0.0.1"],
      ["chroma_emulator", "Razer-Chroma-REST-API-Emulator (Port 54235)", "Stellt nur die Chroma-REST-API bereit, nicht das native Chroma-SDK (DLL). Programme, die die REST-API nutzen, steuern Lumen ohne Razer Synapse. Programme mit nativem SDK (z. B. Wallpaper Engine) erreicht das nicht. Nicht aktivieren, solange Synapse läuft"],
      ["cs2_gsi", "Counter-Strike 2 Game State Integration (Port 27184)", "Team-Farbe (CT blau, T orange) und Bombe (rot blinkend, entschärft grün). Schreibt eine .cfg in den CS2-Ordner; CS2 danach neu starten"],
      ["gamesense_emulator", "SteelSeries-GameSense-Emulator (Port 51248)", "Spiele mit GameSense-Unterstützung (z. B. Apex Legends, falls vorhanden) steuern Lumen ohne SteelSeries GG. Legt coreProps.json an; nicht aktivieren, solange SteelSeries GG läuft"],
    ];
    for (const [key, title, desc] of items) {
      const row = document.createElement("label");
      row.className = "settings-row";
      row.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">${title}</span><span class="settings-row-desc">${desc}</span></div>`;
      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = !!mods[key];
      chk.onchange = async () => {
        mods[key] = chk.checked;
        store = await invoke("set_modules", { modules: mods });
        renderSettingsModal();
      };
      row.appendChild(chk);
      grp.appendChild(row);
    }
    body.appendChild(grp);
  } else if (settingsTab === "automation") {
    const autoCfg = structuredClone(store.automation || { lock_stealth: true, temp_warning_c: 45.0, api_enabled: true, api_port: 27182, rules: [] });
    const saveAuto = async (next) => { store = await invoke("set_automation_settings", { automation: next }); };
    const ruleGroup = document.createElement("div");
    ruleGroup.className = "settings-group";
    ruleGroup.innerHTML = `<div class="settings-group-title">Automatisierung &amp; Schutz</div>`;

    if (mods.local_api) {
      const apiRow = document.createElement("label");
      apiRow.className = "settings-row";
      apiRow.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">HTTP-API aktiv (127.0.0.1:${autoCfg.api_port || 27182})</span><span class="settings-row-desc">GET /status · POST /profile?name=… · POST /notify · POST /off</span></div>`;
      const apiChk = document.createElement("input");
      apiChk.type = "checkbox";
      apiChk.checked = autoCfg.api_enabled !== false;
      apiChk.onchange = () => { autoCfg.api_enabled = apiChk.checked; saveAuto(autoCfg); };
      apiRow.appendChild(apiChk);
      ruleGroup.appendChild(apiRow);
    }

    // SECTION Smartphone-Companion
    {
      const remote = store.remote || { enabled: false, port: 27183, devices: [] };
      const remoteRow = document.createElement("label");
      remoteRow.className = "settings-row";
      remoteRow.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">Smartphone-Companion (Port ${remote.port || 27183})</span><span class="settings-row-desc">Steuerung per Smartphone-Webapp im WLAN. Der Zugriff ist nur nach Kopplung per QR-Code möglich und auf das lokale Netzwerk beschränkt. Die Verbindung ist unverschlüsselt (HTTP): nur im eigenen, vertrauenswürdigen WLAN einschalten, nicht in Gäste- oder öffentlichen Netzen</span></div>`;
      const remoteChk = document.createElement("input");
      remoteChk.type = "checkbox";
      remoteChk.checked = !!remote.enabled;
      remoteChk.onchange = async () => {
        try {
          store = await invoke("set_remote_settings", { enabled: remoteChk.checked, port: remote.port || 27183 });
        } catch (e) {
          toast(String(e), "err");
        }
        renderSettingsModal();
      };
      remoteRow.appendChild(remoteChk);
      ruleGroup.appendChild(remoteRow);

      if (remote.enabled) {
        const sub = document.createElement("div");
        sub.className = "settings-subgroup";
        const subTitle = document.createElement("div");
        subTitle.className = "settings-group-title";
        subTitle.textContent = `Smartphone-Companion · gekoppelte Geräte (${(remote.devices || []).length})`;
        sub.appendChild(subTitle);
        const pairBox = document.createElement("div");
        pairBox.className = "settings-row";
        const info = document.createElement("div");
        info.className = "settings-row-info";
        info.innerHTML = `<span class="settings-row-title">Smartphone koppeln</span><span class="settings-row-desc">QR-Code mit der Kamera scannen (Smartphone und PC im selben WLAN). Der Code ist 5 Minuten gültig und nur einmal verwendbar</span>`;
        const qr = document.createElement("div");
        qr.style.cssText = "margin-top:10px;max-width:220px";
        const btnPair = document.createElement("button");
        btnPair.className = "btn btn-xs";
        btnPair.textContent = "QR-Code anzeigen";
        btnPair.onclick = async () => {
          try {
            const p = await invoke("start_remote_pairing");
            qr.innerHTML = p.svg;
            const link = document.createElement("div");
            link.className = "settings-row-desc";
            link.textContent = p.url;
            qr.appendChild(link);
            const known = (store.remote?.devices || []).length;
            const timer = setInterval(async () => {
              if (!qr.isConnected) return clearInterval(timer);
              store = await invoke("get_store");
              if ((store.remote?.devices || []).length > known) {
                clearInterval(timer);
                renderSettingsModal();
              }
            }, 2000);
            setTimeout(() => clearInterval(timer), p.expires_secs * 1000);
          } catch (e) {
            qr.textContent = String(e);
          }
        };
        info.appendChild(qr);
        pairBox.append(info, btnPair);
        sub.appendChild(pairBox);

        for (const dev of remote.devices || []) {
          const devRow = document.createElement("div");
          devRow.className = "settings-row";
          const seen = dev.last_seen_unix ? new Date(dev.last_seen_unix * 1000).toLocaleString() : "nie";
          const devInfo = document.createElement("div");
          devInfo.className = "settings-row-info";
          const devTitle = document.createElement("span");
          devTitle.className = "settings-row-title";
          devTitle.textContent = dev.name;
          const devDesc = document.createElement("span");
          devDesc.className = "settings-row-desc";
          devDesc.textContent = `Zuletzt aktiv: ${seen}`;
          devInfo.append(devTitle, devDesc);
          const btnRevoke = document.createElement("button");
          btnRevoke.className = "btn btn-xs";
          btnRevoke.textContent = "Entfernen";
          btnRevoke.onclick = async () => {
            store = await invoke("revoke_remote_device", { id: dev.id });
            renderSettingsModal();
          };
          devRow.append(devInfo, btnRevoke);
          sub.appendChild(devRow);
        }
        ruleGroup.appendChild(sub);
      }
    }
    // !SECTION Smartphone-Companion

    const lockRow = document.createElement("label");
    lockRow.className = "settings-row";
    lockRow.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">Stealth bei Bildschirmsperre / Standby</span><span class="settings-row-desc">Schaltet LEDs bei Windows-Sperre oder Monitor-Aus automatisch dunkel</span></div>`;
    const lockChk = document.createElement("input");
    lockChk.type = "checkbox";
    lockChk.checked = autoCfg.lock_stealth;
    lockChk.onchange = () => { autoCfg.lock_stealth = lockChk.checked; saveAuto(autoCfg); };
    lockRow.appendChild(lockChk);
    ruleGroup.appendChild(lockRow);

    ruleGroup.appendChild(
      buildSlider("Wassertemp-Warnung (0 = aus)", autoCfg.temp_warning_c ?? 45, 0, 60, 1, (v) => (v === 0 ? "Aus" : `${Math.round(v)} °C`), (v) => {
        autoCfg.temp_warning_c = v;
        saveAuto(autoCfg);
      }, 45)
    );
    body.appendChild(ruleGroup);
  } else if (settingsTab === "cooling") {
    const cool = structuredClone(store.cooling || { apply_on_start: false, pump_mode: "balanced", fans: [] });
    while ((cool.fans || []).length < 3) cool.fans.push({ mode: "curve", fixed_duty: 50, points: [[25,30],[30,40],[35,55],[40,75],[45,90],[50,100],[60,100]] });
    const saveCool = async () => { store = await invoke("set_cooling_settings", { cooling: cool }); };

    const tel = aioTelemetry;
    const stats = document.createElement("div");
    stats.className = "cooling-stats";
    const mkStat = (l, v) => `<div class="cooling-stat-box"><span class="cooling-stat-lbl">${l}</span><span class="cooling-stat-val mono">${v}</span></div>`;
    stats.innerHTML =
      mkStat("Wasser", tel ? `${tel.liquid_temp_c.toFixed(1)} °C` : latestPreview?.liquid > 0 ? `${latestPreview.liquid.toFixed(1)} °C` : "–") +
      mkStat("Pumpe", tel ? `${tel.pump_rpm} RPM` : "–") +
      mkStat("Lüfter 1 / 2", tel ? `${tel.fan_rpms[0] ?? 0} / ${tel.fan_rpms[1] ?? 0}` : "–") +
      mkStat("Lüfter 3", tel && tel.fan_rpms.length > 2 ? `${tel.fan_rpms[2]} RPM` : "–");
    body.appendChild(stats);

    const g1 = document.createElement("div");
    g1.className = "settings-group";
    g1.innerHTML = `<div class="settings-group-title">H150i Pumpe &amp; Startverhalten</div>`;
    const pRow = document.createElement("div");
    pRow.className = "action-row";
    const pSel = document.createElement("select");
    for (const [m, lbl] of [["quiet", "Pumpe: Leise"], ["balanced", "Pumpe: Ausbalanciert"], ["extreme", "Pumpe: Extrem"]]) {
      const o = document.createElement("option");
      o.value = m; o.textContent = lbl;
      if (cool.pump_mode === m) o.selected = true;
      pSel.appendChild(o);
    }
    pSel.onchange = () => { cool.pump_mode = pSel.value; saveCool(); };
    const startChkLbl = document.createElement("label");
    startChkLbl.className = "toggle-chip";
    const startChk = document.createElement("input");
    startChk.type = "checkbox";
    startChk.checked = !!cool.apply_on_start;
    startChk.onchange = () => { cool.apply_on_start = startChk.checked; saveCool(); };
    startChkLbl.append(startChk, document.createTextNode("Beim Start automatisch anwenden"));
    const applyBtn = document.createElement("button");
    applyBtn.className = "btn btn-primary";
    applyBtn.textContent = "Auf H150i anwenden";
    applyBtn.onclick = async () => {
      applyBtn.disabled = true;
      try {
        await invoke("apply_cooling_now");
        aioTelemetry = await invoke("get_aio_telemetry").catch(() => null);
        toast("H150i Kühlung übernommen");
        rerender();
      } catch (e) {
        toast(String(e), "err");
      } finally {
        applyBtn.disabled = false;
      }
    };
    pRow.append(pSel, startChkLbl, applyBtn);
    g1.appendChild(pRow);
    body.appendChild(g1);

    for (let fi = 0; fi < 3; fi++) {
      const fc = cool.fans[fi];
      const fg = document.createElement("div");
      fg.className = "settings-group";
      const head = document.createElement("div");
      head.className = "hw-override-head";
      head.innerHTML = `<span class="settings-group-title">Radiator-Lüfter ${fi + 1}</span>`;
      const mSel = document.createElement("select");
      for (const [mv, ml] of [["curve", "Temperatur-Kurve"], ["fixed", "Feste Drehzahl (%)"]]) {
        const o = document.createElement("option"); o.value = mv; o.textContent = ml;
        if (fc.mode === mv) o.selected = true;
        mSel.appendChild(o);
      }
      mSel.onchange = async () => { fc.mode = mSel.value; await saveCool(); rerender(); };
      head.appendChild(mSel);
      fg.appendChild(head);

      if (fc.mode === "fixed") {
        fg.appendChild(buildSlider("Feste Leistung", fc.fixed_duty ?? 50, 0, 100, 5, (v) => `${Math.round(v)} %`, (v) => {
          fc.fixed_duty = Math.round(v);
          saveCool();
        }, 50));
      } else {
        for (let pi = 0; pi < 7; pi++) {
          if (!fc.points[pi]) fc.points[pi] = [25 + pi * 5, 30 + pi * 10];
        }
        const waterC = tel ? tel.liquid_temp_c : (latestPreview?.liquid || 30);

        const presetsRow = document.createElement("div");
        presetsRow.className = "action-row";
        for (const [pLbl, pts] of [
          ["Leise", [[25,20],[30,28],[35,38],[40,52],[45,70],[50,88],[60,100]]],
          ["Balanciert", [[25,30],[30,40],[35,55],[40,75],[45,90],[50,100],[60,100]]],
          ["Leistung", [[25,45],[30,60],[35,75],[40,88],[45,100],[50,100],[60,100]]],
        ]) {
          const pb = document.createElement("button");
          pb.className = "btn btn-xs";
          pb.textContent = pLbl;
          pb.onclick = async () => {
            fc.points = pts.map((p) => [...p]);
            await saveCool();
            rerender();
          };
          presetsRow.appendChild(pb);
        }
        fg.appendChild(presetsRow);

        const svgWrap = document.createElement("div");
        svgWrap.className = "curve-svg-wrap";
        const svgNS = "http://www.w3.org/2000/svg";
        const svg = document.createElementNS(svgNS, "svg");
        svg.setAttribute("viewBox", "0 0 420 140");
        svg.classList.add("curve-svg");
        const padL = 28, padR = 12, padT = 10, padB = 20;
        const cw = 420 - padL - padR;
        const ch = 140 - padT - padB;
        const toX = (t) => padL + ((t - 15) / 45) * cw;
        const toY = (d) => padT + (1 - d / 100) * ch;
        const fromX = (px) => Math.round(Math.max(15, Math.min(60, 15 + ((px - padL) / cw) * 45)));
        const fromY = (py) => Math.round(Math.max(0, Math.min(100, (1 - (py - padT) / ch) * 100)));

        const gradId = `curve-grad-${document.querySelectorAll(".curve-svg").length}-${Math.random().toString(36).slice(2, 7)}`;
        const drawSvg = () => {
          svg.innerHTML =
            `<defs><linearGradient id="${gradId}" gradientUnits="userSpaceOnUse" x1="${padL}" x2="${420 - padR}" y1="0" y2="0"><stop offset="0" stop-color="#21c8ff"/><stop offset=".4" stop-color="#7a5cff"/><stop offset=".72" stop-color="#e04cf0"/><stop offset="1" stop-color="#ff8a3d"/></linearGradient></defs>`;
          for (const d of [0, 25, 50, 75, 100]) {
            const y = toY(d);
            const ln = document.createElementNS(svgNS, "line");
            ln.setAttribute("x1", padL); ln.setAttribute("x2", 420 - padR);
            ln.setAttribute("y1", y); ln.setAttribute("y2", y);
            ln.setAttribute("stroke", "#1d2231"); ln.setAttribute("stroke-width", "1");
            svg.appendChild(ln);
            const tx = document.createElementNS(svgNS, "text");
            tx.setAttribute("x", 4); tx.setAttribute("y", y + 3);
            tx.setAttribute("fill", "#8089a1"); tx.setAttribute("font-size", "8");
            tx.textContent = `${d}%`;
            svg.appendChild(tx);
          }
          for (const tVal of [20, 30, 40, 50, 60]) {
            const x = toX(tVal);
            const ln = document.createElementNS(svgNS, "line");
            ln.setAttribute("x1", x); ln.setAttribute("x2", x);
            ln.setAttribute("y1", padT); ln.setAttribute("y2", 140 - padB);
            ln.setAttribute("stroke", "#171b27"); ln.setAttribute("stroke-width", "1");
            svg.appendChild(ln);
            const tx = document.createElementNS(svgNS, "text");
            tx.setAttribute("x", x - 9); tx.setAttribute("y", 135);
            tx.setAttribute("fill", "#8089a1"); tx.setAttribute("font-size", "8");
            tx.textContent = `${tVal}°`;
            svg.appendChild(tx);
          }

          // Live Wassertemperatur-Linie
          const wx = toX(Math.max(15, Math.min(60, waterC)));
          const wLn = document.createElementNS(svgNS, "line");
          wLn.setAttribute("x1", wx); wLn.setAttribute("x2", wx);
          wLn.setAttribute("y1", padT); wLn.setAttribute("y2", 140 - padB);
          wLn.setAttribute("stroke", "#7fdcff"); wLn.setAttribute("stroke-dasharray", "3 3");
          wLn.setAttribute("stroke-width", "1.2");
          svg.appendChild(wLn);

          const sorted = [...fc.points].sort((a, b) => a[0] - b[0]);
          const pathD = sorted.map((p, idx) => `${idx === 0 ? "M" : "L"}${toX(p[0]).toFixed(1)},${toY(p[1]).toFixed(1)}`).join(" ");
          const areaD = `${pathD} L${toX(sorted[sorted.length - 1][0]).toFixed(1)},${toY(0)} L${toX(sorted[0][0]).toFixed(1)},${toY(0)} Z`;
          const area = document.createElementNS(svgNS, "path");
          area.setAttribute("d", areaD);
          area.setAttribute("fill", `url(#${gradId})`);
          area.setAttribute("opacity", "0.16");
          svg.appendChild(area);

          const line = document.createElementNS(svgNS, "path");
          line.setAttribute("d", pathD);
          line.setAttribute("fill", "none");
          line.setAttribute("stroke", `url(#${gradId})`);
          line.setAttribute("stroke-linejoin", "round");
          line.setAttribute("stroke-width", "2");
          svg.appendChild(line);

          fc.points.forEach((pt, pi) => {
            const c = document.createElementNS(svgNS, "circle");
            c.setAttribute("cx", toX(pt[0]));
            c.setAttribute("cy", toY(pt[1]));
            c.setAttribute("r", "5");
            c.setAttribute("fill", "#0c0e14");
            c.setAttribute("stroke", "#ffffff");
            c.setAttribute("stroke-width", "2");
            c.classList.add("curve-node");
            c.onmousedown = (ev) => {
              ev.preventDefault();
              const onMove = (mv) => {
                const rect = svg.getBoundingClientRect();
                const sx = ((mv.clientX - rect.left) / rect.width) * 420;
                const sy = ((mv.clientY - rect.top) / rect.height) * 140;
                pt[0] = fromX(sx);
                pt[1] = fromY(sy);
                drawSvg();
                const inputs = grid.querySelectorAll("input");
                if (inputs[pi * 2]) inputs[pi * 2].value = pt[0];
                if (inputs[pi * 2 + 1]) inputs[pi * 2 + 1].value = pt[1];
              };
              const onUp = () => {
                window.removeEventListener("mousemove", onMove);
                window.removeEventListener("mouseup", onUp);
                saveCool();
              };
              window.addEventListener("mousemove", onMove);
              window.addEventListener("mouseup", onUp);
            };
            svg.appendChild(c);
          });
        };

        const grid = document.createElement("div");
        grid.className = "curve-pts";
        for (let pi = 0; pi < 7; pi++) {
          const pt = fc.points[pi];
          const cell = document.createElement("div");
          cell.className = "curve-pt";
          cell.innerHTML = `<span>°C</span>`;
          const tInp = document.createElement("input");
          tInp.type = "number"; tInp.min = 15; tInp.max = 60; tInp.value = pt[0];
          tInp.onchange = () => { pt[0] = Math.max(15, Math.min(60, Number(tInp.value) || 30)); drawSvg(); saveCool(); };
          const dLbl = document.createElement("span"); dLbl.textContent = "%";
          const dInp = document.createElement("input");
          dInp.type = "number"; dInp.min = 0; dInp.max = 100; dInp.value = pt[1];
          dInp.onchange = () => { pt[1] = Math.max(0, Math.min(100, Number(dInp.value) || 50)); drawSvg(); saveCool(); };
          cell.append(tInp, dLbl, dInp);
          grid.appendChild(cell);
        }
        drawSvg();
        svgWrap.appendChild(svg);
        fg.append(svgWrap, grid);
      }
      body.appendChild(fg);
    }
  } else if (settingsTab === "boardfans") {
    const bf = structuredClone(store.board_fans || { enabled: false, fans: [] });
    bf.fans = bf.fans || [];
    const n = boardFans.fans.length;
    while (bf.fans.length < n) bf.fans.push({ name: "", mode: "auto", fixed_duty: 50, source: "temp1", points: [[30,30],[40,45],[50,65],[60,85],[70,100]] });
    const saveBf = async () => { store = await invoke("set_board_fans", { boardFans: bf }); };

    const warn = document.createElement("div");
    warn.className = "hint-box";
    warn.textContent = "Lumen steuert die Lüfter direkt über den Super-I/O-Chip (" + boardFans.chip + "). Mindestens 20 % Drehzahl werden immer gehalten. Beim Beenden von Lumen übernimmt wieder die BIOS-Automatik; nach einem Absturz stellt Lumen sie beim nächsten Start wieder her. Kanal 1 ist bei vielen Boards CPU_FAN bzw. der Pumpenanschluss – dort bitte vorsichtig sein; bei einer AIO-Wasserkühlung zeigt er oft nur die Pumpendrehzahl und lässt sich nicht regeln. Nicht gleichzeitig mit FanControl o. Ä. nutzen.";
    body.appendChild(warn);

    const g0 = document.createElement("div");
    g0.className = "settings-group";
    g0.innerHTML = `<div class="settings-group-title">Sensoren (Chip)</div>`;
    const temps = document.createElement("div");
    temps.className = "cooling-stats";
    temps.innerHTML = boardFans.temps.map((_, i) => `<div class="cooling-stat-box"><span class="cooling-stat-lbl">Sensor ${i}</span><span class="cooling-stat-val mono" data-bf-temp="${i}">–</span></div>`).join("");
    g0.appendChild(temps);
    const enRow = document.createElement("label");
    enRow.className = "settings-row";
    enRow.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">Lüftersteuerung aktivieren</span><span class="settings-row-desc">Ohne diesen Schalter liest Lumen nur und schreibt nie auf den Chip.</span></div>`;
    const enChk = document.createElement("input");
    enChk.type = "checkbox";
    enChk.checked = !!bf.enabled;
    enChk.onchange = async () => { bf.enabled = enChk.checked; await saveBf(); };
    enRow.appendChild(enChk);
    g0.appendChild(enRow);
    body.appendChild(g0);

    for (let i = 0; i < n; i++) {
      const fc = bf.fans[i];
      const fg = document.createElement("div");
      fg.className = "settings-group";
      const head = document.createElement("div");
      head.className = "hw-override-head";
      const nameInp = document.createElement("input");
      nameInp.type = "text";
      nameInp.placeholder = `Lüfter ${i + 1}`;
      nameInp.value = fc.name || "";
      nameInp.onchange = () => { fc.name = nameInp.value.trim(); saveBf(); };
      const live = document.createElement("span");
      live.className = "mono";
      live.innerHTML = `<span data-bf-rpm="${i}">–</span> · <span data-bf-duty="${i}">–</span>`;
      const mSel = document.createElement("select");
      for (const [mv, ml] of [["auto", "BIOS-Automatik"], ["fixed", "Feste Drehzahl (%)"], ["curve", "Kurve"]]) {
        const o = document.createElement("option"); o.value = mv; o.textContent = ml;
        if (fc.mode === mv) o.selected = true;
        mSel.appendChild(o);
      }
      mSel.onchange = async () => { fc.mode = mSel.value; await saveBf(); rerender(); };
      head.append(nameInp, live, mSel);
      fg.appendChild(head);

      if (fc.mode === "fixed") {
        fg.appendChild(buildSlider("Feste Leistung", Math.max(20, fc.fixed_duty ?? 50), 20, 100, 5, (v) => `${Math.round(v)} %`, (v) => {
          fc.fixed_duty = Math.round(v);
          saveBf();
        }, 50));
      } else if (fc.mode === "curve") {
        const srcRow = document.createElement("div");
        srcRow.className = "action-row";
        const sSel = document.createElement("select");
        const srcs = boardFans.temps.map((_, k) => [`temp${k}`, `Chip-Sensor ${k} (°C)`]);
        srcs.push(["liquid", "Kühlflüssigkeit H150i (°C)"], ["cpu", "CPU-Last (%)"], ["gpu", "GPU-Last (%)"]);
        for (const [sv, sl] of srcs) {
          const o = document.createElement("option"); o.value = sv; o.textContent = sl;
          if (fc.source === sv) o.selected = true;
          sSel.appendChild(o);
        }
        sSel.onchange = () => { fc.source = sSel.value; saveBf(); };
        srcRow.append(document.createTextNode("Quelle: "), sSel);
        fg.appendChild(srcRow);
        const grid = document.createElement("div");
        grid.className = "curve-pts";
        for (let pi = 0; pi < 5; pi++) {
          if (!fc.points[pi]) fc.points[pi] = [30 + pi * 10, 30 + pi * 17];
          const pt = fc.points[pi];
          const cell = document.createElement("div");
          cell.className = "curve-pt";
          cell.innerHTML = `<span>Wert</span>`;
          const xInp = document.createElement("input");
          xInp.type = "number"; xInp.min = 0; xInp.max = 100; xInp.value = pt[0];
          xInp.onchange = () => { pt[0] = Math.max(0, Math.min(100, Number(xInp.value) || 0)); saveBf(); };
          const dLbl = document.createElement("span"); dLbl.textContent = "%";
          const dInp = document.createElement("input");
          dInp.type = "number"; dInp.min = 20; dInp.max = 100; dInp.value = pt[1];
          dInp.onchange = () => { pt[1] = Math.max(20, Math.min(100, Number(dInp.value) || 50)); saveBf(); };
          cell.append(xInp, dLbl, dInp);
          grid.appendChild(cell);
        }
        fg.appendChild(grid);
      }
      body.appendChild(fg);
    }
    boardFans.fans.forEach((f, i) => {
      const r = body.querySelector(`[data-bf-rpm="${i}"]`);
      if (r) r.textContent = f.rpm == null ? "–" : `${f.rpm} U/min`;
      const d = body.querySelector(`[data-bf-duty="${i}"]`);
      if (d) d.textContent = f.duty_pct == null ? "–" : `${f.duty_pct} %`;
    });
    boardFans.temps.forEach((t, i) => {
      const e = body.querySelector(`[data-bf-temp="${i}"]`);
      if (e) e.textContent = t == null ? "–" : `${t.toFixed(0)} °C`;
    });
  } else if (settingsTab === "smarthome") {
    const sh = structuredClone(store.smarthome || { ha_url: "http://homeassistant.local:8123", ha_token: "", ha_entities: [], yeelights: [], wleds: [], sync_interval_ms: 300 });
    const saveSh = async (rerenderUi = true) => {
      store = await invoke("set_smarthome_settings", { smarthome: sh });
      if (rerenderUi) {
        renderSidebarLeft();
        if (scope.kind === "smarthome") renderInspector();
      }
    };

    const shHint = document.createElement("div");
    shHint.className = "hint-box";
    shHint.textContent = "Alle eingebundenen Home-Assistant-Leuchten, Yeelights und WLED-Strips erscheinen direkt in der 2D-Ansicht und können dort per Drag & Drop positioniert werden.";
    body.appendChild(shHint);

    const haGrp = document.createElement("div");
    haGrp.className = "settings-group";
    haGrp.innerHTML = `<div class="settings-group-title">Home Assistant (Yeelight Stripes &amp; Leuchten)</div>`;
    const urlInp = document.createElement("input"); urlInp.className = "input"; urlInp.placeholder = "http://homeassistant.local:8123"; urlInp.value = sh.ha_url;
    urlInp.onchange = () => { sh.ha_url = urlInp.value; saveSh(false); };
    const tokInp = document.createElement("input"); tokInp.className = "input"; tokInp.type = "password"; tokInp.placeholder = "Long-Lived Access Token"; tokInp.value = sh.ha_token;
    tokInp.onchange = () => { sh.ha_token = tokInp.value; saveSh(false); };
    const haRow = document.createElement("div"); haRow.className = "action-row";
    const btnFetch = document.createElement("button"); btnFetch.className = "btn btn-primary"; btnFetch.textContent = "Lichter aus HA laden";
    btnFetch.onclick = async () => {
      btnFetch.disabled = true;
      try {
        haDiscovered = await invoke("discover_ha_lights", { url: sh.ha_url, token: sh.ha_token });
        toast(`${haDiscovered.length} Licht(er) in Home Assistant gefunden`);
        renderSettingsModal();
      } catch (e) {
        toast(String(e), "err");
      } finally {
        btnFetch.disabled = false;
      }
    };
    haRow.append(btnFetch);
    haGrp.append(urlInp, tokInp, haRow);
    const haNotice = document.createElement("div");
    haNotice.className = "hint-box";
    haNotice.hidden = true;
    haGrp.appendChild(haNotice);
    invoke("get_smarthome_notice").then((text) => {
      haNotice.textContent = text || "";
      haNotice.hidden = !text;
    }).catch(() => {});
    haGrp.appendChild(buildSlider("Sync-Intervall", sh.sync_interval_ms ?? 300, 150, 2000, 50, (v) => `${Math.round(v)} ms`, (v) => {
      sh.sync_interval_ms = Math.round(v); saveSh(false);
    }, 300));

    // Ausgewählte / entdeckte HA Lichter
    const knownIds = new Set(sh.ha_entities.map((e) => e.entity_id));
    for (const d of haDiscovered) {
      if (!knownIds.has(d.entity_id)) {
        const row = document.createElement("label");
        row.className = "settings-row";
        row.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">${escHtml(d.name)}</span><span class="settings-row-desc mono">${escHtml(d.entity_id)} (${escHtml(d.state)})</span></div>`;
        const addBtn = document.createElement("button"); addBtn.className = "btn btn-xs"; addBtn.textContent = "+ Einbinden";
        addBtn.onclick = async () => {
          sh.ha_entities.push({ entity_id: d.entity_id, label: d.name, enabled: true, sample_pos: nextRoomSamplePos(sh) });
          await saveSh();
          renderSettingsModal();
        };
        row.appendChild(addBtn);
        haGrp.appendChild(row);
      }
    }
    for (let i = 0; i < sh.ha_entities.length; i++) {
      const ent = sh.ha_entities[i];
      const pos = Array.isArray(ent.sample_pos) ? ent.sample_pos : [0.5, 0.5];
      const row = document.createElement("div"); row.className = "hw-override-head";
      const chk = document.createElement("input"); chk.type = "checkbox"; chk.checked = ent.enabled;
      chk.onchange = () => { ent.enabled = chk.checked; saveSh(); };
      const lbl = document.createElement("span"); lbl.style.flex = "1"; lbl.textContent = `${ent.label || ent.entity_id} (${ent.entity_id})`;
      const posLbl = document.createElement("span"); posLbl.className = "mono"; posLbl.style.fontSize = "12px"; posLbl.style.color = "var(--dim)";
      posLbl.textContent = `${Math.round(pos[0] * 100)}% / ${Math.round(pos[1] * 100)}%`;
      const focusBtn = document.createElement("button"); focusBtn.className = "btn btn-xs"; focusBtn.textContent = "2D";
      focusBtn.title = "In 2D-Ansicht auswählen & positionieren";
      focusBtn.onclick = () => {
        scope = { kind: "smarthome", nodeType: "ha", index: i };
        closeSettingsModal();
        renderAll();
      };
      const del = document.createElement("button"); del.className = "btn btn-xs"; del.textContent = "✕";
      del.onclick = async () => {
        sh.ha_entities.splice(i, 1);
        if (scope.kind === "smarthome" && scope.nodeType === "ha") scope = { kind: "global" };
        await saveSh();
        renderSettingsModal();
      };
      row.append(chk, lbl, posLbl, focusBtn, del);
      haGrp.appendChild(row);
    }
    body.appendChild(haGrp);

    // Direkte Yeelight TCP + WLED DDP
    const lanGrp = document.createElement("div");
    lanGrp.className = "settings-group";
    lanGrp.innerHTML = `<div class="settings-group-title">Direkt im LAN (Yeelight TCP &amp; WLED DDP)</div>`;
    const lanActs = document.createElement("div"); lanActs.className = "action-row";
    const addYee = document.createElement("button"); addYee.className = "btn btn-sm"; addYee.textContent = "+ Yeelight IP";
    addYee.onclick = async () => {
      const ip = await openModal("Yeelight IP (LAN-Steuerung muss in App aktiv sein)", "192.168.1.50");
      if (ip) { sh.yeelights.push({ ip, name: "Yeelight", enabled: true, sample_pos: nextRoomSamplePos(sh) }); await saveSh(); renderSettingsModal(); }
    };
    const addWled = document.createElement("button"); addWled.className = "btn btn-sm"; addWled.textContent = "+ WLED (DDP)";
    addWled.onclick = async () => {
      const host = await openModal("WLED IP / Hostname", "192.168.1.60");
      if (host) { sh.wleds.push({ host, name: "WLED Strip", led_count: 60, enabled: true, sample_pos: nextRoomSamplePos(sh) }); await saveSh(); renderSettingsModal(); }
    };
    lanActs.append(addYee, addWled);
    lanGrp.appendChild(lanActs);
    sh.yeelights.forEach((y, idx) => {
      const pos = Array.isArray(y.sample_pos) ? y.sample_pos : [0.5, 0.5];
      const row = document.createElement("div"); row.className = "hw-override-head";
      const chk = document.createElement("input"); chk.type = "checkbox"; chk.checked = y.enabled !== false;
      chk.onchange = () => { y.enabled = chk.checked; saveSh(); };
      const lbl = document.createElement("span"); lbl.className = "mono"; lbl.style.flex = "1"; lbl.textContent = `Yeelight: ${y.ip}`;
      const posLbl = document.createElement("span"); posLbl.className = "mono"; posLbl.style.fontSize = "12px"; posLbl.style.color = "var(--dim)";
      posLbl.textContent = `${Math.round(pos[0] * 100)}% / ${Math.round(pos[1] * 100)}%`;
      const focusBtn = document.createElement("button"); focusBtn.className = "btn btn-xs"; focusBtn.textContent = "2D";
      focusBtn.onclick = () => { scope = { kind: "smarthome", nodeType: "yeelight", index: idx }; closeSettingsModal(); renderAll(); };
      const del = document.createElement("button"); del.className = "btn btn-xs"; del.textContent = "✕";
      del.onclick = async () => {
        sh.yeelights.splice(idx, 1);
        if (scope.kind === "smarthome" && scope.nodeType === "yeelight") scope = { kind: "global" };
        await saveSh();
        renderSettingsModal();
      };
      row.append(chk, lbl, posLbl, focusBtn, del); lanGrp.appendChild(row);
    });
    sh.wleds.forEach((w, idx) => {
      const pos = Array.isArray(w.sample_pos) ? w.sample_pos : [0.5, 0.2];
      const row = document.createElement("div"); row.className = "hw-override-head";
      const chk = document.createElement("input"); chk.type = "checkbox"; chk.checked = w.enabled !== false;
      chk.onchange = () => { w.enabled = chk.checked; saveSh(); };
      const lbl = document.createElement("span"); lbl.className = "mono"; lbl.style.flex = "1"; lbl.textContent = `WLED DDP: ${w.host} (${Number(w.led_count)} LEDs)`;
      const posLbl = document.createElement("span"); posLbl.className = "mono"; posLbl.style.fontSize = "12px"; posLbl.style.color = "var(--dim)";
      posLbl.textContent = `${Math.round(pos[0] * 100)}% / ${Math.round(pos[1] * 100)}%`;
      const focusBtn = document.createElement("button"); focusBtn.className = "btn btn-xs"; focusBtn.textContent = "2D";
      focusBtn.onclick = () => { scope = { kind: "smarthome", nodeType: "wled", index: idx }; closeSettingsModal(); renderAll(); };
      const del = document.createElement("button"); del.className = "btn btn-xs"; del.textContent = "✕";
      del.onclick = async () => {
        sh.wleds.splice(idx, 1);
        if (scope.kind === "smarthome" && scope.nodeType === "wled") scope = { kind: "global" };
        await saveSh();
        renderSettingsModal();
      };
      row.append(chk, lbl, posLbl, focusBtn, del); lanGrp.appendChild(row);
    });
    body.appendChild(lanGrp);
  } else if (settingsTab === "nanoleaf") {
    const nl = structuredClone(store.nanoleaf || { devices: [] });
    const saveNl = async () => { store = await invoke("set_nanoleaf_settings", { nanoleaf: nl }); };

    const addGrp = document.createElement("div");
    addGrp.className = "settings-group";
    addGrp.innerHTML = `<div class="settings-group-title">Nanoleaf direkt koppeln (ohne Home Assistant)</div><div class="settings-row-desc">Halte den Power-Button am Nanoleaf-Controller 5–7 Sekunden gedrückt bis die LED blinkt, und klicke dann auf „Koppeln“.</div>`;
    const pairRow = document.createElement("div"); pairRow.className = "action-row";
    const ipInp = document.createElement("input"); ipInp.className = "input"; ipInp.style.flex = "1"; ipInp.placeholder = "Nanoleaf IP (z. B. 192.168.178.42)";
    const pairBtn = document.createElement("button"); pairBtn.className = "btn btn-primary"; pairBtn.textContent = "Koppeln & Layout laden";
    pairBtn.onclick = async () => {
      pairBtn.disabled = true;
      try {
        const dev = await invoke("pair_nanoleaf_device", { ip: ipInp.value, token: null });
        nl.devices = nl.devices.filter((d) => d.ip !== dev.ip);
        nl.devices.push(dev);
        await saveNl();
        toast(`${dev.name} gekoppelt (${dev.panels.length} Panels)!`);
        renderSettingsModal();
      } catch (e) {
        toast(String(e), "err");
      } finally {
        pairBtn.disabled = false;
      }
    };
    pairRow.append(ipInp, pairBtn);
    addGrp.appendChild(pairRow);
    body.appendChild(addGrp);

    nl.devices.forEach((d, idx) => {
      const card = document.createElement("div"); card.className = "settings-group";
      const head = document.createElement("div"); head.className = "hw-override-head";
      const chk = document.createElement("input"); chk.type = "checkbox"; chk.checked = d.enabled;
      chk.onchange = () => { d.enabled = chk.checked; saveNl(); };
      const title = document.createElement("span"); title.style.flex = "1"; title.textContent = `${d.name} (${d.ip} · ${d.panels.length} Panels)`;
      const del = document.createElement("button"); del.className = "btn btn-xs"; del.textContent = "Entfernen";
      del.onclick = async () => { nl.devices.splice(idx, 1); await saveNl(); renderSettingsModal(); };
      head.append(chk, title, del);
      card.appendChild(head);
      card.appendChild(buildSlider("Helligkeit", d.brightness, 0, 255, 1, (v) => `${Math.round((v / 255) * 100)}%`, (v) => {
        d.brightness = Math.round(v); saveNl();
      }, 200));
      body.appendChild(card);
    });
  } else if (settingsTab === "plugins") {
    const pCfg = structuredClone(store.plugins || { openrgb_host: "127.0.0.1", openrgb_port: 6742 });
    const savePlug = async () => { store = await invoke("set_plugins_settings", { plugins: pCfg }); };

    if (mods.openrgb_bridge) {
      const og = document.createElement("div"); og.className = "settings-group";
      og.innerHTML = `<div class="settings-group-title">OpenRGB SDK Bridge (Port 6742)</div>`;
      const row = document.createElement("div"); row.className = "action-row";
      const hInp = document.createElement("input"); hInp.className = "input"; hInp.style.flex = "1"; hInp.value = pCfg.openrgb_host;
      hInp.onchange = () => { pCfg.openrgb_host = hInp.value; savePlug(); };
      const pInp = document.createElement("input"); pInp.className = "input"; pInp.type = "number"; pInp.style.width = "84px"; pInp.value = pCfg.openrgb_port;
      pInp.onchange = () => { pCfg.openrgb_port = Number(pInp.value) || 6742; savePlug(); };
      const testBtn = document.createElement("button"); testBtn.className = "btn btn-primary"; testBtn.textContent = "SDK testen";
      testBtn.onclick = async () => {
        try {
          openRgbList = await invoke("probe_openrgb_devices", { host: pCfg.openrgb_host, port: Number(pCfg.openrgb_port) });
          toast(`${openRgbList.length} OpenRGB-Gerät(e) gefunden`);
          renderSettingsModal();
        } catch (e) { toast(String(e), "err"); }
      };
      row.append(hInp, pInp, testBtn);
      og.appendChild(row);
      for (const od of openRgbList) {
        const line = document.createElement("div"); line.className = "action-row";
        const txt = document.createElement("span"); txt.className = "settings-row-desc mono"; txt.style.flex = "1";
        txt.textContent = `• [${od.index}] ${od.name} (${od.vendor}) · ${od.led_count} LEDs`;
        const nodes = store.smarthome.openrgb_nodes || (store.smarthome.openrgb_nodes = []);
        const adopted = nodes.some((n) => n.key === od.key);
        const ab = document.createElement("button"); ab.className = "btn btn-sm";
        ab.textContent = adopted ? "In 2D-Ansicht ✓" : "In 2D-Ansicht übernehmen";
        ab.disabled = adopted;
        ab.onclick = async () => {
          nodes.push({
            key: od.key, name: od.name, led_count: od.led_count, enabled: true, brightness: 255,
            group: "", sample_pos: nextRoomSamplePos(store.smarthome), anchor: null,
          });
          await saveRoomTarget("openrgb");
          toast(`${od.name} übernommen`);
          renderAll();
          renderSettingsModal();
        };
        line.append(txt, ab);
        og.appendChild(line);
      }
      body.appendChild(og);
    }

    if (mods.wasm_plugins) {
      const pg = document.createElement("div"); pg.className = "settings-group";
      pg.innerHTML = `<div class="settings-group-title">WASM &amp; HID-JSON Plugins</div>`;
      const pRow = document.createElement("div"); pRow.className = "action-row";
      const bSample = document.createElement("button"); bSample.className = "btn btn-sm"; bSample.textContent = "Beispiel-Plugins anlegen";
      bSample.onclick = async () => {
        try {
          const dir = await invoke("create_sample_plugins_cmd");
          pluginsList = await invoke("list_plugins_cmd");
          toast(`Vorlagen in ${dir}`);
          renderSettingsModal();
        } catch (e) { toast(String(e), "err"); }
      };
      const bDir = document.createElement("button"); bDir.className = "btn btn-sm"; bDir.textContent = "Plugin-Ordner öffnen";
      bDir.onclick = () => invoke("open_plugins_folder");
      pRow.append(bSample, bDir);
      pg.appendChild(pRow);
      if (pluginsList.length === 0) {
        const empty = document.createElement("div"); empty.className = "settings-row-desc";
        empty.textContent = "Keine aktiven .wasm oder .rgbplugin.json Dateien in plugins/ gefunden.";
        pg.appendChild(empty);
      } else {
        for (const pl of pluginsList) {
          const row = document.createElement("label"); row.className = "settings-row";
          row.innerHTML = `<div class="settings-row-info"><span class="settings-row-title">${escHtml(pl.label)}</span><span class="settings-row-desc">${escHtml(pl.status)}</span></div>`;
          const chk = document.createElement("input"); chk.type = "checkbox"; chk.checked = pl.enabled;
          chk.onchange = async () => {
            let hash = null;
            if (chk.checked) {
              chk.checked = false;
              const risk = pl.kind === "wasm"
                ? `${pl.file} führt fremden Programmcode aus (abgeschottet).`
                : `${pl.file} darf beliebige Daten an das angegebene USB-Gerät senden.`;
              if (!(await confirmModal("Plugin aktivieren?", `${risk} Nur aktivieren, wenn du die Quelle kennst.`, "Aktivieren"))) return;
              hash = pl.hash;
            }
            try {
              store = await invoke("set_plugin_approval", { file: pl.file, hash });
              pluginsList = await invoke("list_plugins_cmd");
            } catch (e) { toast(String(e), "err"); }
            renderSettingsModal();
          };
          row.appendChild(chk); pg.appendChild(row);
        }
      }
      body.appendChild(pg);
    }

    if (mods.forge) {
      const fg = document.createElement("div"); fg.className = "settings-group";
      fg.innerHTML =
        `<div class="settings-group-title">Custom-Build-Generator</div>` +
        `<div class="settings-row-desc">Analysiert deine verbaute Hardware (oder eine <code>discover.json</code>) und erzeugt eine vorkonfigurierte <code>hardware.json</code> inklusive GitHub-Actions-Befehl für einen eigenen, schlanken Build.</div>`;

      const fRow = document.createElement("div"); fRow.className = "labeled-row";
      const mkLabeled = (lblText, inp) => {
        const col = document.createElement("label");
        col.className = "labeled-col";
        col.innerHTML = `<span>${lblText}</span>`;
        col.appendChild(inp);
        return col;
      };
      const fName = document.createElement("input");
      fName.className = "input";
      fName.placeholder = "z. B. MeinSetupRGB";
      fName.value = forgePlan?.app_name || "Lumen-Custom";

      const fCnt = document.createElement("input");
      fCnt.className = "input mono";
      fCnt.type = "number"; fCnt.min = 1; fCnt.max = 12;
      fCnt.value = 3;

      const fLeds = document.createElement("input");
      fLeds.className = "input mono";
      fLeds.type = "number"; fLeds.min = 1; fLeds.max = 64;
      fLeds.value = 8;

      fRow.append(
        mkLabeled("App-Name", fName),
        mkLabeled("Lüfter-Anzahl", fCnt),
        mkLabeled("LEDs pro Lüfter", fLeds)
      );
      fg.appendChild(fRow);

      const fActs = document.createElement("div"); fActs.className = "action-row";
      const bLocal = document.createElement("button"); bLocal.className = "btn btn-sm btn-primary"; bLocal.textContent = "Diesen PC analysieren";
      bLocal.onclick = async () => {
        try {
          forgePlan = await invoke("forge_generate", { appName: fName.value, scanJson: null, fanLedsPerFan: Number(fLeds.value) || 8, fanCount: Number(fCnt.value) || 3 });
          renderSettingsModal();
        } catch (e) { toast(String(e), "err"); }
      };
      const bUpload = document.createElement("button"); bUpload.className = "btn btn-sm"; bUpload.textContent = "discover.json laden…";
      bUpload.onclick = async () => {
        const raw = await openModal("Ausgabe von `discover_hardware.py --json` einfügen", "", true);
        if (raw) {
          try {
            forgePlan = await invoke("forge_generate", { appName: fName.value, scanJson: raw, fanLedsPerFan: Number(fLeds.value) || 8, fanCount: Number(fCnt.value) || 3 });
            renderSettingsModal();
          } catch (e) { toast(String(e), "err"); }
        }
      };
      fActs.append(bLocal, bUpload);
      if (forgePlan) {
        const bExp = document.createElement("button"); bExp.className = "btn btn-sm"; bExp.textContent = "Konfiguration exportieren";
        bExp.onclick = async () => {
          try { toast(`Exportiert nach ${await invoke("forge_export", { plan: forgePlan })}`); } catch (e) { toast(String(e), "err"); }
        };
        fActs.appendChild(bExp);
      }
      fg.appendChild(fActs);

      if (forgePlan) {
        const pre = document.createElement("pre");
        pre.className = "diag-log";
        pre.textContent =
          `Erkannte Treiber: ${forgePlan.detected_drivers.join(", ") || "keine"}\n` +
          `Weitere RGB-HID (OpenRGB): ${forgePlan.unknown_rgb_hid.length}\n` +
          `Karten in hardware.json: ${forgePlan.hardware_json.length}\n` +
          `GitHub Build-Befehl:\n${forgePlan.gh_command}`;
        fg.appendChild(pre);
      }
      body.appendChild(fg);
    }
  }
}

async function openSettingsModal() {
  if (!appVersion) appVersion = await invoke("get_app_version").catch(() => "");
  renderSettingsModal();
  document.getElementById("settings-modal").classList.remove("hidden");
}

function closeSettingsModal() {
  document.getElementById("settings-modal").classList.add("hidden");
}

function renderAll() {
  if (!store) return;
  renderHeader();
  renderSidebarLeft();
  renderInspector();
  if (!document.getElementById("settings-modal").classList.contains("hidden")) {
    renderSettingsModal();
  }
  if (fanModalOpen()) renderFanModal();
}

// --- HTML5 Canvas Live-Vorschau ---

function resizeCanvas() {
  const rect = wrap.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.floor(rect.width * dpr));
  const h = Math.max(1, Math.floor(rect.height * dpr));
  if (canvas.width === w && canvas.height === h) return;
  canvas.width = w;
  canvas.height = h;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  lastDrawTs = 0;
}

// --- Licht: vorgerenderte, additive Leucht-Sprites statt teurem shadowBlur ---

const glowSprites = new Map();

function glowSprite(r, g, b) {
  // Farbton auf volle Helligkeit normieren und grob rastern, die Intensität steckt im Alpha
  const k = 15 / Math.max(r, g, b, 1);
  const q = [r, g, b].map((v) => Math.round(v * k) * 17);
  const key = (q[0] << 16) | (q[1] << 8) | q[2];
  let c = glowSprites.get(key);
  if (!c) {
    if (glowSprites.size > 600) glowSprites.clear();
    c = document.createElement("canvas");
    c.width = c.height = 64;
    const g2 = c.getContext("2d");
    const grad = g2.createRadialGradient(32, 32, 0, 32, 32, 32);
    const rgb = q.join(",");
    grad.addColorStop(0, `rgba(${rgb},0.62)`);
    grad.addColorStop(0.3, `rgba(${rgb},0.26)`);
    grad.addColorStop(0.62, `rgba(${rgb},0.07)`);
    grad.addColorStop(1, `rgba(${rgb},0)`);
    g2.fillStyle = grad;
    g2.fillRect(0, 0, 64, 64);
    glowSprites.set(key, c);
  }
  return c;
}

function drawGlow(x, y, radius, r, g, b, strength = 1) {
  const peak = Math.max(r, g, b);
  if (peak < 8) return;
  ctx.globalAlpha = Math.min(1, Math.pow(peak / 255, 0.65) * strength);
  ctx.drawImage(glowSprite(r, g, b), x - radius, y - radius, radius * 2, radius * 2);
}

// Lichtschein hinter einer Karte; points = [x, y, r, g, b]
function drawAmbient(points) {
  if (!points.length) return;
  const step = Math.max(1, Math.ceil(points.length / 14));
  const strength = Math.min(0.85, 1.9 / Math.sqrt(Math.ceil(points.length / step)));
  ctx.save();
  ctx.globalCompositeOperation = "lighter";
  for (let i = 0; i < points.length; i += step) {
    const [x, y, r, g, b] = points[i];
    drawGlow(x, y, 88, r, g, b, strength);
  }
  ctx.restore();
}

function deviceLedColors(dev, rgbBuf) {
  const base = dev.slot_index !== null && dev.slot_index !== undefined ? dev.rgb_base : -1;
  if (!dev.connected || !rgbBuf || base < 0) return null;
  const n = dev.local_leds.length;
  return base + n * 3 <= rgbBuf.length ? rgbBuf.slice(base, base + n * 3) : null;
}

// Mittlere Farbe der LEDs in einem Teilbereich der Karte (normierte Koordinaten)
function tintIn(dev, cols, x0, x1, y0, y1) {
  if (!cols) return null;
  let r = 0, g = 0, b = 0, n = 0;
  dev.local_leds.forEach(([x, y], i) => {
    if (x < x0 || x > x1 || y < y0 || y > y1) return;
    r += cols[i * 3];
    g += cols[i * 3 + 1];
    b += cols[i * 3 + 2];
    n++;
  });
  if (!n || r + g + b < 12 * n) return null;
  return `${Math.round(r / n)},${Math.round(g / n)},${Math.round(b / n)}`;
}

function drawCardBase(bx, by, bw, bh, radius, isSel, dim = false) {
  if (isSel) {
    ctx.strokeStyle = "rgba(142, 125, 255, 0.22)";
    ctx.lineWidth = 7;
    roundRect(ctx, bx, by, bw, bh, radius);
    ctx.stroke();
  }
  const fill = ctx.createLinearGradient(0, by, 0, by + bh);
  fill.addColorStop(0, dim ? "rgba(20, 23, 34, 0.9)" : "rgba(25, 29, 43, 0.95)");
  fill.addColorStop(1, dim ? "rgba(11, 13, 19, 0.9)" : "rgba(12, 14, 21, 0.93)");
  ctx.fillStyle = fill;
  roundRect(ctx, bx, by, bw, bh, radius);
  ctx.fill();
  ctx.strokeStyle = isSel ? "#a394ff" : "rgba(190, 202, 255, 0.13)";
  ctx.lineWidth = isSel ? 1.6 : 1;
  ctx.stroke();
}

function drawFan(cx, cy, r, spin, tint, frame) {
  const line = "rgba(190, 202, 255, 0.14)";
  if (frame) {
    ctx.fillStyle = "rgba(6, 8, 13, 0.75)";
    ctx.strokeStyle = line;
    roundRect(ctx, cx - frame, cy - frame, frame * 2, frame * 2, 7);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = "rgba(190, 202, 255, 0.2)";
    for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
      ctx.beginPath();
      ctx.arc(cx + sx * (frame - 5), cy + sy * (frame - 5), 1.5, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.fillStyle = "#090b11";
  ctx.strokeStyle = line;
  ctx.beginPath();
  ctx.arc(cx, cy, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();
  // Geschwungene Blätter, vom Licht der LEDs eingefärbt
  const tip = frame ? r * 0.6 : r * 0.88;
  const hub = frame ? r * 0.22 : r * 0.3;
  ctx.fillStyle = tint ? `rgba(${tint},0.26)` : "rgba(150, 162, 200, 0.12)";
  for (let b = 0; b < 7; b++) {
    const a = spin + (b * Math.PI * 2) / 7;
    const at = (d, rad) => [cx + Math.cos(a + d) * rad, cy + Math.sin(a + d) * rad];
    ctx.beginPath();
    ctx.moveTo(...at(0, hub));
    ctx.quadraticCurveTo(...at(0.1, tip * 0.7), ...at(0.5, tip));
    ctx.arc(cx, cy, tip, a + 0.5, a + 1.02);
    ctx.quadraticCurveTo(...at(0.72, tip * 0.62), ...at(0.62, hub));
    ctx.closePath();
    ctx.fill();
  }
  ctx.fillStyle = "#1a1e2b";
  ctx.beginPath();
  ctx.arc(cx, cy, hub, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();
}

function drawSilhouette(dev, bx, by, bw, bh, isSel, sc = 1, cols = null) {
  ctx.save();
  drawCardBase(bx, by, bw, bh, Math.max(5, 10 * sc), isSel, !dev.connected);

  const padX = Math.round(10 * sc);
  const padTop = Math.round(26 * sc);
  const padBot = Math.round(10 * sc);
  const areaW = bw - padX * 2;
  const areaH = bh - padTop - padBot;
  const ax = bx + padX;
  const ay = by + padTop;

  const LINE = "rgba(190, 202, 255, 0.16)";
  const FAINT = "rgba(190, 202, 255, 0.08)";
  const BODY = "rgba(6, 8, 13, 0.78)";
  const PART = "rgba(150, 165, 215, 0.1)";
  const spin = dev.connected ? (performance.now() / 1400) % (Math.PI * 2) : 0;
  ctx.strokeStyle = LINE;
  ctx.fillStyle = BODY;
  ctx.lineWidth = 1;

  const box = (x, y, w, h, r, fill = null, stroke = null) => {
    roundRect(ctx, x, y, w, h, Math.min(r, w / 2, h / 2));
    if (fill) {
      ctx.fillStyle = fill;
      ctx.fill();
    }
    if (stroke) {
      ctx.strokeStyle = stroke;
      ctx.stroke();
    }
  };

  if (dev.id === "fans_rear" || dev.id === "fans_top" || dev.id === "fans_front") {
    const spots = dev.id === "fans_rear"
      ? [[0.5, 0.5]]
      : dev.id === "fans_top"
        ? [[0.256, 0.5], [0.744, 0.5]]
        : [[0.5, 0.1694], [0.5, 0.5], [0.5, 0.8306]];
    for (const [fx, fy] of spots) {
      const tint = dev.id === "fans_top"
        ? tintIn(dev, cols, fx - 0.24, fx + 0.24, 0, 1)
        : tintIn(dev, cols, 0, 1, dev.id === "fans_front" ? fy - 0.16 : 0, dev.id === "fans_front" ? fy + 0.16 : 1);
      drawFan(ax + areaW * fx, ay + areaH * fy, 33 * sc, spin, tint, 38 * sc);
    }
  } else if (dev.id === "ram") {
    const sticks = Math.max(1, Math.round(dev.led_count / 10));
    const denom = Math.max(1, sticks - 1);
    const sw = 17 * sc;
    for (let m = 0; m < sticks; m++) {
      const ratio = sticks === 1 ? 0.5 : 0.20 + (0.60 * m) / denom;
      const mx = ax + areaW * ratio - sw * 0.5;
      const tint = tintIn(dev, cols, ratio - 0.06, ratio + 0.06, 0, 1);
      box(mx, ay, sw, areaH, 4, BODY, LINE);
      // Leuchtleiste und Kühlrippen
      box(mx + sw / 2 - 4, ay + areaH * 0.12 - 6, 8, areaH * 0.76 + 12, 4, tint ? `rgba(${tint},0.24)` : PART);
      ctx.strokeStyle = FAINT;
      ctx.beginPath();
      for (let y = ay + 9; y < ay + areaH - 6; y += 7) {
        ctx.moveTo(mx + 1.5, y);
        ctx.lineTo(mx + 3.5, y);
        ctx.moveTo(mx + sw - 3.5, y);
        ctx.lineTo(mx + sw - 1.5, y);
      }
      ctx.stroke();
    }
  } else if (dev.id === "aio") {
    const cx = ax + areaW * 0.5;
    const cy = ay + areaH * 0.5;
    const r = Math.min(areaW, areaH) * 0.44;
    const tint = tintIn(dev, cols, 0, 1, 0, 1);
    ctx.beginPath();
    ctx.arc(cx, cy, r + 2, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    // Glaskuppel mit Spiegelung
    const dome = ctx.createRadialGradient(cx, cy + r * 0.25, 0, cx, cy, r * 0.58);
    dome.addColorStop(0, tint ? `rgba(${tint},0.3)` : "rgba(150, 165, 215, 0.12)");
    dome.addColorStop(1, "rgba(9, 11, 17, 0.95)");
    ctx.fillStyle = dome;
    ctx.beginPath();
    ctx.arc(cx, cy, r * 0.56, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.strokeStyle = "rgba(255, 255, 255, 0.22)";
    ctx.lineWidth = 1.5;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.arc(cx, cy, r * 0.44, Math.PI * 1.12, Math.PI * 1.5);
    ctx.stroke();
  } else if (dev.id === "gpu") {
    const tint = tintIn(dev, cols, 0, 1, 0, 1);
    // Slotblende, Kontakte, Gehäuse
    box(ax - 3, ay - 2, 4, areaH + 6, 1.5, "rgba(190, 202, 255, 0.24)");
    box(ax + 34, ay + areaH - 1, 74, 5, 1, "rgba(214, 178, 94, 0.4)");
    box(ax + 3, ay - 1, areaW - 4, areaH, 6, BODY, LINE);
    for (const fx of [0.14, 0.5, 0.86]) {
      drawFan(ax + areaW * fx, ay + areaH * 0.5 - 1, 16.5 * sc, spin * 1.0, tint, 0);
    }
  } else if (dev.id === "board") {
    const X = (v) => ax + areaW * v;
    const Y = (v) => ay + areaH * v;
    box(ax, ay - 2, areaW, areaH + 6, 5, BODY, LINE);
    box(X(0.03), Y(0.06), areaW * 0.1, areaH * 0.62, 2.5, PART);
    box(X(0.41), Y(0.3), 16, 15, 2.5, PART, LINE);
    for (let i = 0; i < 4; i++) box(X(0.8) + i * 5, Y(0.04), 2.5, areaH * 0.52, 1, PART);
    box(X(0.16), Y(0.72), areaW * 0.42, 2.5, 1, PART);
    box(X(0.16), Y(1), areaW * 0.3, 2.5, 1, PART);
    box(X(0.84), Y(0.72), 13, 11, 2.5, PART);
  } else if (dev.id === "pad") {
    const X = (v) => ax + areaW * v;
    const Y = (v) => ay + areaH * v;
    ctx.beginPath();
    ctx.moveTo(X(0.26), Y(0.02));
    ctx.lineTo(X(0.74), Y(0.02));
    ctx.bezierCurveTo(X(0.86), Y(0.02), X(0.9), Y(0.5), X(0.93), Y(0.88));
    ctx.bezierCurveTo(X(0.94), Y(1.16), X(0.82), Y(1.14), X(0.77), Y(0.94));
    ctx.quadraticCurveTo(X(0.73), Y(0.76), X(0.64), Y(0.76));
    ctx.lineTo(X(0.36), Y(0.76));
    ctx.quadraticCurveTo(X(0.27), Y(0.76), X(0.23), Y(0.94));
    ctx.bezierCurveTo(X(0.18), Y(1.14), X(0.06), Y(1.16), X(0.07), Y(0.88));
    ctx.bezierCurveTo(X(0.1), Y(0.5), X(0.14), Y(0.02), X(0.26), Y(0.02));
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    // Steuerkreuz, Tasten, Touchpad, Sticks
    box(X(0.22) - 6, Y(0.32) - 2, 12, 4, 1, PART);
    box(X(0.22) - 2, Y(0.32) - 6, 4, 12, 1, PART);
    ctx.fillStyle = "rgba(150, 165, 215, 0.2)";
    for (const [dx, dy] of [[0, -5], [5, 0], [0, 5], [-5, 0]]) {
      ctx.beginPath();
      ctx.arc(X(0.78) + dx, Y(0.32) + dy, 1.9, 0, Math.PI * 2);
      ctx.fill();
    }
    box(X(0.36), Y(0.1), areaW * 0.28, areaH * 0.6, 4, PART, LINE);
    for (const sx of [0.31, 0.69]) {
      ctx.fillStyle = "#121621";
      ctx.beginPath();
      ctx.arc(X(sx), Y(0.66), 5, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
  } else if (dev.id === "mouse") {
    const X = (v) => ax + areaW * v;
    const Y = (v) => ay + areaH * v;
    ctx.beginPath();
    ctx.moveTo(X(0.5), Y(-0.02));
    ctx.bezierCurveTo(X(0.72), Y(-0.02), X(0.77), Y(0.18), X(0.76), Y(0.42));
    ctx.bezierCurveTo(X(0.82), Y(0.78), X(0.74), Y(1.02), X(0.5), Y(1.02));
    ctx.bezierCurveTo(X(0.26), Y(1.02), X(0.18), Y(0.78), X(0.24), Y(0.42));
    ctx.bezierCurveTo(X(0.23), Y(0.18), X(0.28), Y(-0.02), X(0.5), Y(-0.02));
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.strokeStyle = FAINT;
    ctx.beginPath();
    ctx.moveTo(X(0.5), Y(0));
    ctx.lineTo(X(0.5), Y(0.38));
    ctx.moveTo(X(0.24), Y(0.4));
    ctx.quadraticCurveTo(X(0.5), Y(0.34), X(0.76), Y(0.4));
    ctx.stroke();
    box(X(0.5) - 2.5, Y(0.1), 5, 12, 2.5, "#1c2130", LINE);
  } else if (dev.id === "macropad") {
    box(ax, ay - 2, areaW, areaH + 6, 7, BODY, LINE);
    for (const y of [0.28, 0.52, 0.74]) {
      for (const x of [0.2, 0.5, 0.8]) {
        if (x === 0.8 && y === 0.28) continue;
        box(ax + areaW * x - 15, ay + areaH * y - 8, 30, 16, 4, PART, FAINT);
      }
    }
    ctx.fillStyle = "#171b27";
    ctx.strokeStyle = "rgba(190, 202, 255, 0.3)";
    ctx.beginPath();
    ctx.arc(ax + areaW * 0.8, ay + areaH * 0.26, 10, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(ax + areaW * 0.8, ay + areaH * 0.26 - 4);
    ctx.lineTo(ax + areaW * 0.8, ay + areaH * 0.26 - 8);
    ctx.stroke();
  }
  ctx.restore();
}

const isExternalPeripheral = (dev) =>
  ["pad", "macropad", "mouse", "keyboard", "headset"].includes(dev?.hw_id) ||
  ["pad", "macropad", "mouse", "keyboard", "headset"].includes(dev?.id);

function hasAmbilightActive() {
  if (!store) return false;
  const p = activeProfile();
  if (p.global?.effect === "ambilight" || p.global?.overlay?.effect === "ambilight") return true;
  for (const g of Object.values(p.groups || {})) {
    if (g?.effect === "ambilight" || g?.overlay?.effect === "ambilight") return true;
  }
  for (const d of Object.values(p.devices || {})) {
    if (d?.override_effect?.effect === "ambilight") return true;
  }
  return false;
}

function isScreenVisible() {
  if (NO_SCREEN_SYNC) return false;
  if (showScreenMode === "off") return false;
  if (showScreenMode === "on") return true;
  return Boolean(store?.screen_box) || hasAmbilightActive();
}

function hasSurroundingRoom(roomNodes) {
  if (roomNodes.length > 0 || isScreenVisible()) return true;
  return devices.some((d) => isExternalPeripheral(d) && d.connected);
}

let chassisHandleRect = null;
let chassisBoundsCache = null;
let screenHandleRect = null;
let screenBoundsCache = null;

function getScreenBounds(W, H) {
  const raw = Array.isArray(store?.screen_box) && store.screen_box.length >= 4
    ? store.screen_box
    : [0.50, 0.20, 0.42, 0.24];
  const w = Math.max(120, raw[2] * W);
  const h = Math.max(72, raw[3] * H);
  const x = Math.max(14, Math.min(W - w - 14, raw[0] * W - w / 2));
  const y = Math.max(28, Math.min(H - h - 18, raw[1] * H - h / 2));
  return { x, y, w, h, cx: (x + w / 2) / W, cy: (y + h / 2) / H, wn: w / W, hn: h / H };
}

const CHASSIS_MIN_W = 200;
const CHASSIS_MIN_H = 140;

// Gehäuse-Rahmen: frei verschiebbar/skalierbar wie der Monitor; PC-verankerte Geräte wandern und skalieren mit
function getPcBounds(W, H) {
  const raw = Array.isArray(store?.chassis_box) && store.chassis_box.length >= 4
    ? store.chassis_box
    : [0.5, 0.48, 0.84, 0.84];
  const w = Math.max(CHASSIS_MIN_W, Math.min(W - 24, raw[2] * W));
  const h = Math.max(CHASSIS_MIN_H, Math.min(H - 24, raw[3] * H));
  const x = Math.max(12, Math.min(W - w - 12, raw[0] * W - w / 2));
  const y = Math.max(12, Math.min(H - h - 12, raw[1] * H - h / 2));
  return { x, y, w, h };
}

// Anker-Bereiche für Geräte: PC-Gehäuse, Monitor oder frei im Raum (ganzer Canvas)
const ANCHOR_LABELS = {
  pc: { de: "PC-Gehäuse", en: "PC case", tag: "PC", color: "#8e7dff" },
  screen: { de: "Monitor", en: "Monitor", tag: "MON", color: "#38bdf8" },
  room: { de: "Raum / Schreibtisch", en: "Room / desk", tag: "", color: "#8a93a8" },
};

function anchorLabel(anchor) {
  const l = ANCHOR_LABELS[anchor] || ANCHOR_LABELS.room;
  return uiLang === "en" ? l.en : l.de;
}

function getDeviceAnchor(dev) {
  const a = deviceConfig(dev.id).anchor;
  if (a === "pc" || a === "screen" || a === "room") return a;
  return isExternalPeripheral(dev) ? "room" : "pc";
}

function anchorRect(anchor, W, H) {
  if (anchor === "pc") return getPcBounds(W, H);
  if (anchor === "screen") return getScreenBounds(W, H);
  return { x: 0, y: 0, w: W, h: H };
}

// Mittelpunkt-Grenzen, damit Karten komplett im Canvas bleiben (wie beim Zeichnen)
function deviceCenterLimits(W, H, bw, bh, hasRoom) {
  return {
    minX: 14 + bw / 2,
    maxX: W - 14 - bw / 2,
    minY: (hasRoom ? 28 : 12) + bh / 2,
    maxY: H - 14 - bh / 2,
  };
}

// Andock-Ziel für einen Kartenmittelpunkt: sichtbarer Monitor vor PC-Gehäuse, sonst Raum.
// Ist der bisherige Bereich ausgeblendet, bleibt die Verankerung bestehen.
function dockTarget(cx, cy, currentAnchor, W, H) {
  const inside = (r) => cx >= r.x && cx <= r.x + r.w && cy >= r.y && cy <= r.y + r.h;
  if (isScreenVisible() && inside(getScreenBounds(W, H))) return "screen";
  if (showChassis && inside(getPcBounds(W, H))) return "pc";
  if ((currentAnchor === "pc" && !showChassis) || (currentAnchor === "screen" && !isScreenVisible())) return currentAnchor;
  return "room";
}

function getNodeAnchor(node) {
  const a = node.raw.anchor;
  return a === "pc" || a === "screen" ? a : "room";
}

// Kartenposition eines Smart-Home-Knotens: Raum-Knoten nutzen die freie Canvas-Fläche (wie bisher),
// verankerte Knoten liegen mit ihrem Mittelpunkt relativ zu PC-Gehäuse bzw. Monitor
function roomNodeBox(node, bw, bh, W, H) {
  const pos = node.sample_pos;
  const anchor = getNodeAnchor(node);
  if (anchor === "room") {
    return {
      x: Math.round(12 + Math.max(0, Math.min(1, pos[0])) * Math.max(0, W - bw - 24)),
      y: Math.round(12 + Math.max(0, Math.min(1, pos[1])) * Math.max(0, H - bh - 24)),
    };
  }
  const ar = anchorRect(anchor, W, H);
  return {
    x: Math.round(Math.max(12, Math.min(W - bw - 12, ar.x + pos[0] * ar.w - bw / 2))),
    y: Math.round(Math.max(12, Math.min(H - bh - 12, ar.y + pos[1] * ar.h - bh / 2))),
  };
}

// Gegenstück zu roomNodeBox: sample_pos aus der sichtbaren Kartenposition
function roomNodePos(anchor, x, y, bw, bh, W, H) {
  const raw = anchor === "room"
    ? [
        Math.max(0, Math.min(1, (x - 12) / Math.max(1, W - bw - 24))),
        Math.max(0, Math.min(1, (y - 12) / Math.max(1, H - bh - 24))),
      ]
    : (() => {
        const ar = anchorRect(anchor, W, H);
        return [(x + bw / 2 - ar.x) / ar.w, (y + bh / 2 - ar.y) / ar.h];
      })();
  return [Number(raw[0].toFixed(3)), Number(raw[1].toFixed(3))];
}

// Kleine Anker-Marke (PC / MON) oben rechts auf einer Knotenkarte; liefert die belegte Breite
function drawNodeAnchorTag(node, bx, by, bw) {
  const info = ANCHOR_LABELS[getNodeAnchor(node)];
  if (!info.tag) return 0;
  ctx.save();
  ctx.font = "700 9px 'Segoe UI', sans-serif";
  const tagW = Math.round(ctx.measureText(info.tag).width) + 8;
  const tx = bx + bw - tagW - 8;
  ctx.globalAlpha = node.enabled ? 0.75 : 0.45;
  ctx.fillStyle = "rgba(255,255,255,0.04)";
  ctx.strokeStyle = info.color;
  ctx.lineWidth = 1;
  roundRect(ctx, tx, by + 6, tagW, 13, 6.5);
  ctx.fill();
  ctx.stroke();
  ctx.fillStyle = info.color;
  ctx.fillText(info.tag, tx + 4, by + 15.5);
  ctx.restore();
  return tagW + 4;
}

async function setNodeAnchor(node, anchor) {
  const r = roomNodeRects.find((n) => n.nodeType === node.nodeType && n.index === node.index);
  if (!r) return;
  node.raw.sample_pos = roomNodePos(anchor, r.x, r.y, r.w, r.h, wrap.clientWidth, wrap.clientHeight);
  node.raw.anchor = anchor;
  await saveRoomTarget(node.nodeType);
  renderAll();
  toast(`Verankert: ${anchorLabel(anchor)}`);
}

function drawPcCase(pc, hasRoom, active) {
  const edge = active ? "#8e7dff" : (hasRoom ? "rgba(178, 192, 250, 0.27)" : "rgba(178, 192, 250, 0.2)");
  const seam = "rgba(178, 192, 250, 0.1)";
  ctx.save();
  // Standfüße
  ctx.fillStyle = "#1a1e2b";
  roundRect(ctx, pc.x + 22, pc.y + pc.h - 2, 30, 8, 3);
  ctx.fill();
  roundRect(ctx, pc.x + pc.w - 52, pc.y + pc.h - 2, 30, 8, 3);
  ctx.fill();
  // Gehäusekörper
  const body = ctx.createLinearGradient(pc.x, pc.y, pc.x + pc.w * 0.4, pc.y + pc.h);
  body.addColorStop(0, "rgba(20, 23, 34, 0.94)");
  body.addColorStop(1, "rgba(7, 8, 13, 0.94)");
  ctx.fillStyle = body;
  ctx.strokeStyle = edge;
  ctx.lineWidth = 1.5;
  roundRect(ctx, pc.x, pc.y, pc.w, pc.h, 14);
  ctx.fill();
  ctx.stroke();
  // Frontblende mit Mesh und Powerknopf
  const fw = Math.min(46, pc.w * 0.1);
  const fx = pc.x + pc.w - fw;
  ctx.strokeStyle = seam;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(fx - 0.5, pc.y + 2);
  ctx.lineTo(fx - 0.5, pc.y + pc.h - 2);
  ctx.stroke();
  ctx.fillStyle = "rgba(178, 192, 250, 0.09)";
  for (let vy = pc.y + 46, row = 0; vy < pc.y + pc.h - 26; vy += 7, row++) {
    for (let vx = fx + 9 + (row % 2) * 3.5; vx < pc.x + pc.w - 8; vx += 7) ctx.fillRect(vx, vy, 2.2, 2.2);
  }
  ctx.strokeStyle = "rgba(178, 192, 250, 0.38)";
  ctx.lineWidth = 1.4;
  ctx.beginPath();
  ctx.arc(fx + fw / 2, pc.y + 23, 5.5, 0, Math.PI * 2);
  ctx.stroke();
  // Netzteil-Abdeckung unten
  const psuH = Math.min(46, pc.h * 0.16);
  const psuY = pc.y + pc.h - psuH - 4;
  ctx.lineWidth = 1;
  ctx.fillStyle = "rgba(178, 192, 250, 0.035)";
  ctx.strokeStyle = seam;
  roundRect(ctx, pc.x + 8, psuY, pc.w - fw - 16, psuH - 4, 6);
  ctx.fill();
  ctx.stroke();
  // Glasseite mit Spiegelung
  const gx = pc.x + 8;
  const gy = pc.y + 28;
  const gw = pc.w - fw - 16;
  const gh = psuY - gy - 7;
  if (gw > 20 && gh > 20) {
    ctx.fillStyle = "rgba(4, 5, 9, 0.5)";
    roundRect(ctx, gx, gy, gw, gh, 8);
    ctx.fill();
    ctx.stroke();
    ctx.save();
    ctx.clip();
    const shine = ctx.createLinearGradient(gx, gy, gx + gw * 0.5, gy + gh);
    shine.addColorStop(0, "rgba(200, 212, 255, 0.07)");
    shine.addColorStop(1, "rgba(200, 212, 255, 0)");
    ctx.fillStyle = shine;
    for (const [a, b] of [[0.06, 0.26], [0.3, 0.35]]) {
      ctx.beginPath();
      ctx.moveTo(gx + gw * a + gh * 0.3, gy);
      ctx.lineTo(gx + gw * b + gh * 0.3, gy);
      ctx.lineTo(gx + gw * b - gh * 0.2, gy + gh);
      ctx.lineTo(gx + gw * a - gh * 0.2, gy + gh);
      ctx.closePath();
      ctx.fill();
    }
    ctx.restore();
  }
  ctx.fillStyle = "#98a2bd";
  ctx.font = "600 11px 'Segoe UI', sans-serif";
  ctx.fillText(uiLang === "en" ? "⋮⋮ PC case" : "⋮⋮ PC-Gehäuse", pc.x + 12, pc.y + 18);
  ctx.restore();
}

function isOnChassisMoveZone(mx, my) {
  if (!showChassis || !chassisBoundsCache) return false;
  const pc = chassisBoundsCache;
  if (mx < pc.x || mx > pc.x + pc.w || my < pc.y || my > pc.y + pc.h) return false;
  // Kopfzeile oder äußerer Rahmenrand (8px) zum Verschieben des gesamten PCs
  return my <= pc.y + 24 || mx <= pc.x + 8 || mx >= pc.x + pc.w - 8 || my >= pc.y + pc.h - 8;
}

let lastDrawTs = 0;
let lastDomTs = 0;
let gridCache = null;
const DRAW_INTERVAL_MS = 50;

// Einzelne LED: weicher Schein, exakte Farbe im Kern, kleiner Glanzpunkt
function glowFill(x, y, r, red, green, blue, lum, enabled = true) {
  const lit = enabled && lum > 8;
  if (enabled && lum > 18) {
    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    drawGlow(x, y, r * 3.6, red, green, blue, 0.9);
    ctx.restore();
  }
  ctx.fillStyle = lit ? `rgb(${red},${green},${blue})` : "#232838";
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fill();
  if (lit) {
    ctx.fillStyle = "rgba(255, 255, 255, 0.32)";
    ctx.beginPath();
    ctx.arc(x - r * 0.28, y - r * 0.3, r * 0.3, 0, Math.PI * 2);
    ctx.fill();
  }
}

let screenGridCanvas = null;

// 8×4-Bildschirmraster weich hochskaliert
function getScreenPicture(sg) {
  if (!screenGridCanvas) {
    screenGridCanvas = document.createElement("canvas");
    screenGridCanvas.width = 8;
    screenGridCanvas.height = 4;
  }
  const g = screenGridCanvas.getContext("2d");
  const img = g.createImageData(8, 4);
  for (let i = 0; i < 32; i++) {
    img.data[i * 4] = sg[i * 3];
    img.data[i * 4 + 1] = sg[i * 3 + 1];
    img.data[i * 4 + 2] = sg[i * 3 + 2];
    img.data[i * 4 + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  return screenGridCanvas;
}

function getGridCanvas(W, H) {
  if (gridCache && gridCache.w === W && gridCache.h === H) return gridCache.canvas;
  const c = document.createElement("canvas");
  c.width = Math.max(1, Math.ceil(W));
  c.height = Math.max(1, Math.ceil(H));
  const g = c.getContext("2d");
  g.fillStyle = "#1b2030";
  for (let gx = 24; gx < W; gx += 28) {
    for (let gy = 24; gy < H; gy += 28) g.fillRect(gx, gy, 1.5, 1.5);
  }
  gridCache = { w: W, h: H, canvas: c };
  return c;
}

function scheduleDraw() {
  setTimeout(() => drawCanvas(performance.now()), document.hidden ? 500 : DRAW_INTERVAL_MS);
}

function drawCanvas(ts) {
  // Pausiert bei verstecktem Fenster; Takt über Timer statt 144-Hz-rAF
  if (document.hidden || ts - lastDrawTs < DRAW_INTERVAL_MS - 2) {
    scheduleDraw();
    return;
  }
  lastDrawTs = ts;
  const W = wrap.clientWidth;
  const H = wrap.clientHeight;
  ctx.clearRect(0, 0, W, H);

  ctx.save();
  ctx.translate(cam.panX, cam.panY);
  ctx.scale(cam.zoom, cam.zoom);

  ctx.drawImage(getGridCanvas(W, H), 0, 0);

  const roomNodes = store ? getRoomNodes() : [];
  const screenVis = isScreenVisible();
  const scrBtn = document.getElementById("btn-toggle-screen");
  if (scrBtn) scrBtn.classList.toggle("active", screenVis);
  const hasRoom = hasSurroundingRoom(roomNodes);
  const pc = getPcBounds(W, H);
  const dockTargetNow = dragState?.type === "card" || dragState?.type === "roomNode" ? dragState.dock : null;

  // Kleiner Raum um das PC-Chassis (bei SmartHome, Nanoleaf oder externer Peripherie)
  if (hasRoom) {
    ctx.save();
    ctx.fillStyle = "rgba(150, 165, 220, 0.025)";
    ctx.strokeStyle = dockTargetNow === "room" ? "#8a93b8" : "rgba(178, 192, 250, 0.15)";
    ctx.lineWidth = 1.5;
    ctx.setLineDash([7, 5]);
    roundRect(ctx, 10, 10, W - 20, H - 20, 16);
    ctx.fill();
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = "#828ca8";
    ctx.font = "600 11px 'Segoe UI', sans-serif";
    ctx.fillText(uiLang === "en" ? "Room & desk" : "Raum & Schreibtisch", 22, 26);
    ctx.restore();
  }

  // Optionales PC-Gehäuse im Hintergrund
  chassisHandleRect = null;
  chassisBoundsCache = showChassis ? pc : null;
  if (showChassis) {
    ctx.save();
    drawPcCase(pc, hasRoom, dragState?.type === "chassisMove" || dragState?.type === "chassisResize" || dockTargetNow === "pc");
    // Resize-Anfasser unten rechts am PC-Chassis
    const hx = pc.x + pc.w - 4;
    const hy = pc.y + pc.h - 4;
    ctx.strokeStyle = dragState?.type === "chassisResize" ? "#8e7dff" : "#3a4252";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(hx - 10, hy); ctx.lineTo(hx, hy - 10);
    ctx.moveTo(hx - 5, hy); ctx.lineTo(hx, hy - 5);
    ctx.stroke();
    chassisHandleRect = { x: hx - 16, y: hy - 16, w: 22, h: 22 };
    ctx.restore();
  }

  // Optionale Monitor-Zone für Screen-Sync (Ambilight)
  screenHandleRect = null;
  screenBoundsCache = null;
  if (store && screenVis) {
    const sb = getScreenBounds(W, H);
    screenBoundsCache = sb;
    ctx.save();
    // Monitor-Standfuß unten
    const standW = Math.min(84, sb.w * 0.28);
    ctx.fillStyle = "#12161e";
    ctx.strokeStyle = "#313848";
    ctx.lineWidth = 1;
    ctx.fillRect(sb.x + sb.w / 2 - 5, sb.y + sb.h, 10, 8);
    roundRect(ctx, sb.x + sb.w / 2 - standW / 2, sb.y + sb.h + 7, standW, 5, 2.5);
    ctx.fill();
    ctx.stroke();

    // Lichthof des Bildschirminhalts
    const sg = latestPreview?.screen_grid;
    const ambOn = hasAmbilightActive();
    const picture = ambOn && Array.isArray(sg) && sg.length >= 8 * 4 * 3;
    if (picture) {
      ctx.save();
      ctx.globalCompositeOperation = "lighter";
      const spread = Math.max(sb.w / 8, sb.h / 4) * 1.9;
      for (let i = 0; i < 32; i++) {
        const c = i % 8;
        const row = i >> 3;
        if (c > 0 && c < 7 && row > 0 && row < 3) continue;
        drawGlow(sb.x + ((c + 0.5) / 8) * sb.w, sb.y + ((row + 0.5) / 4) * sb.h, spread, sg[i * 3], sg[i * 3 + 1], sg[i * 3 + 2], 0.45);
      }
      ctx.restore();
    }

    // Monitor-Panel
    ctx.fillStyle = "rgba(12, 14, 22, 0.92)";
    ctx.strokeStyle = dragState?.type === "screenMove" || dragState?.type === "screenResize" || dockTargetNow === "screen" ? "#38bdf8" : "rgba(178, 192, 250, 0.27)";
    ctx.lineWidth = 1.6;
    roundRect(ctx, sb.x, sb.y, sb.w, sb.h, 8);
    ctx.fill();
    ctx.stroke();

    // Live 8x4 Ambilight-Vorschau im Monitor (wenn Screen-Sync aktiv ist)
    if (picture) {
      ctx.save();
      roundRect(ctx, sb.x + 6, sb.y + 22, sb.w - 12, sb.h - 28, 5);
      ctx.clip();
      ctx.globalAlpha = 0.88;
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(getScreenPicture(sg), sb.x + 6, sb.y + 22, sb.w - 12, sb.h - 28);
      ctx.restore();
    } else {
      ctx.fillStyle = "rgba(4, 5, 9, 0.6)";
      ctx.strokeStyle = "rgba(178, 192, 250, 0.1)";
      ctx.lineWidth = 1;
      roundRect(ctx, sb.x + 6, sb.y + 22, sb.w - 12, sb.h - 28, 5);
      ctx.fill();
      ctx.stroke();
    }

    ctx.fillStyle = ambOn ? "#9be0ff" : "#98a2bd";
    ctx.font = "600 11px 'Segoe UI', sans-serif";
    ctx.fillText("⋮⋮ Monitor", sb.x + 9, sb.y + 15);

    // Resize-Anfasser unten rechts am Monitor
    const shx = sb.x + sb.w - 4;
    const shy = sb.y + sb.h - 4;
    ctx.strokeStyle = dragState?.type === "screenResize" ? "#38bdf8" : "#4a5272";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(shx - 10, shy); ctx.lineTo(shx, shy - 10);
    ctx.moveTo(shx - 5, shy); ctx.lineTo(shx, shy - 5);
    ctx.stroke();
    screenHandleRect = { x: shx - 16, y: shy - 16, w: 22, h: 22 };
    ctx.restore();
  }

  if (!store) {
    ctx.restore();
    scheduleDraw();
    return;
  }

  // Snap-Hilfslinien beim Ziehen (Karten: Pixelposition, Smart-Home-Knoten: normiert auf den Canvas)
  if (snapGuides.x !== null) {
    const sx = snapGuides.px ? snapGuides.x : snapGuides.x * W;
    ctx.save();
    ctx.strokeStyle = "rgba(142, 125, 255, 0.7)";
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(sx, 0);
    ctx.lineTo(sx, H);
    ctx.stroke();
    ctx.restore();
  }
  if (snapGuides.y !== null) {
    const sy = snapGuides.px ? snapGuides.y : snapGuides.y * H;
    ctx.save();
    ctx.strokeStyle = "rgba(142, 125, 255, 0.7)";
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(0, sy);
    ctx.lineTo(W, sy);
    ctx.stroke();
    ctx.restore();
  }

  const rgbBuf = latestPreview ? latestPreview.rgb : null;
  const roomColors = latestPreview?.room_colors || {};
  const prof = activeProfile();
  deviceRects = [];

  const placed = devices.map((dev) => {
    const [rawW, rawH] = getBoxSize(dev);
    const pos = getCanvasPos(dev);
    const anchor = getDeviceAnchor(dev);
    const ar = anchorRect(anchor, W, H);
    const bw = Math.round(rawW);
    const bh = Math.round(rawH);
    const minY = hasRoom ? 28 : 12;
    return {
      dev, anchor, bw, bh,
      bx: Math.round(Math.max(14, Math.min(W - bw - 14, ar.x + pos[0] * ar.w - bw / 2))),
      by: Math.round(Math.max(minY, Math.min(H - bh - 14, ar.y + pos[1] * ar.h - bh / 2))),
      cols: deviceLedColors(dev, rgbBuf),
    };
  });

  // Ausgewählte Geräte liegen obenauf; Klicktests laufen über dieselbe Reihenfolge
  const isPicked = ({ dev }) => selectedDeviceIds.has(dev.id) || ((scope.kind === "device" || scope.kind === "leds") && scope.id === dev.id);
  placed.sort((a, b) => isPicked(a) - isPicked(b));

  // Erst das Licht aller Geräte, dann die Karten darüber
  for (const { dev, bx, by, bw, bh, cols } of placed) {
    if (!cols) continue;
    drawAmbient(dev.local_leds.map(([lx, ly], i) => [
      bx + 10 + lx * (bw - 20), by + 26 + ly * (bh - 36), cols[i * 3], cols[i * 3 + 1], cols[i * 3 + 2],
    ]));
  }
  for (const node of roomNodes) {
    const cols = roomColors[node.previewKey] || [];
    if (!node.enabled || !cols.length) continue;
    const leaf = node.nodeType === "nanoleaf";
    const strip = node.nodeType === "wled" || node.nodeType === "openrgb";
    const [bw, bh] = leaf ? [134, 104] : strip ? [156, 58] : [148, 54];
    const { x, y } = roomNodeBox(node, bw, bh, W, H);
    if (leaf) {
      drawAmbient((node.raw.panels || []).slice(0, cols.length).map((p, i) => [x + 14 + p.x * (bw - 28), y + 26 + p.y * (bh - 36), ...cols[i]]));
    } else if (strip) {
      const n = Math.min(8, cols.length);
      drawAmbient(Array.from({ length: n }, (_, i) => [x + bw * ((i + 0.5) / n), y + 44, ...cols[Math.floor((i / n) * cols.length)]]));
    } else {
      drawAmbient([[x + 20, y + bh / 2, ...cols[0]]]);
    }
  }

  for (const { dev, anchor, bx, by, bw, bh, cols } of placed) {
    const sc = 1;
    const isSel = isPicked({ dev });

    drawSilhouette(dev, bx, by, bw, bh, isSel, sc, cols);

    const padX = Math.round(10 * sc);
    const padTop = Math.round(26 * sc);
    const padBot = Math.round(10 * sc);

    // Anker-Marke (PC / MON) oben rechts: zeigt, woran das Gerät andockt
    const anchorTag = ANCHOR_LABELS[anchor].tag;
    let tagW = 0;
    if (anchorTag) {
      ctx.font = "700 9px 'Segoe UI', sans-serif";
      tagW = Math.round(ctx.measureText(anchorTag).width) + 8;
      const tx = bx + bw - padX - tagW + 2;
      ctx.fillStyle = "rgba(255,255,255,0.04)";
      ctx.strokeStyle = dev.connected ? ANCHOR_LABELS[anchor].color : "#4a5366";
      ctx.globalAlpha = 0.75;
      ctx.lineWidth = 1;
      roundRect(ctx, tx, by + 6, tagW, 13, 6.5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = dev.connected ? ANCHOR_LABELS[anchor].color : "#4a5366";
      ctx.fillText(anchorTag, tx + 4, by + 15.5);
      ctx.globalAlpha = 1;
    }

    // Kopfzeile
    ctx.fillStyle = dev.connected ? "#eef1fa" : "#8089a1";
    ctx.font = "600 11.5px 'Segoe UI', sans-serif";
    let lblTxt = dev.label;
    const maxLblW = bw - padX * 2 - (tagW ? tagW + 2 : 0);
    if (ctx.measureText(lblTxt).width > maxLblW) {
      while (lblTxt.length > 3 && ctx.measureText(lblTxt + "…").width > maxLblW) {
        lblTxt = lblTxt.slice(0, -1);
      }
      lblTxt += "…";
    }
    ctx.fillText(lblTxt, bx + padX, by + Math.round(16 * sc) + (sc < 1 ? 1 : 1));
    if (!dev.connected) {
      ctx.fillStyle = "#98a2bd";
      ctx.font = "11px 'Segoe UI', sans-serif";
      ctx.fillText(tr("disconnected"), bx + padX, by + bh - Math.max(4, Math.round(7 * sc)));
    }

    const areaW = bw - padX * 2;
    const areaH = bh - padTop - padBot;
    const leds = [];
    const ledOv = prof.devices[dev.id]?.led_overrides || {};

    for (let i = 0; i < dev.local_leds.length; i++) {
      const [lx, ly] = dev.local_leds[i];
      const cx = bx + padX + lx * areaW;
      const cy = by + padTop + ly * areaH;
      const radius = 4.6 * sc;

      let r = 38, g = 42, b = 50;
      if (cols) {
        r = cols[i * 3];
        g = cols[i * 3 + 1];
        b = cols[i * 3 + 2];
      }

      const lum = r + g + b;
      glowFill(cx, cy, radius, r, g, b, lum);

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

  // Nanoleaf-Wandlayout & Smart-Home Raum-Nodes auf dem Canvas darstellen (wenn Module aktiv)
  roomNodeRects = [];
  const fitText = (text, maxW) => {
    const str = String(text || "");
    if (ctx.measureText(str).width <= maxW) return str;
    let lo = 0, hi = str.length;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (ctx.measureText(str.slice(0, mid) + "…").width <= maxW) lo = mid;
      else hi = mid - 1;
    }
    return str.slice(0, lo) + "…";
  };

  for (const node of roomNodes) {
    const pos = node.sample_pos;
    const isSel = scope.kind === "smarthome" && scope.nodeType === node.nodeType && scope.index === node.index;
    const cols = roomColors[node.previewKey] || [];

    if (node.nodeType === "nanoleaf") {
      const bw = 134, bh = 104;
      const { x: bx, y: by } = roomNodeBox(node, bw, bh, W, H);
      ctx.save();
      drawCardBase(bx, by, bw, bh, 10, isSel, !node.enabled);
      const tagW = drawNodeAnchorTag(node, bx, by, bw);
      ctx.fillStyle = node.enabled ? "#eef1fa" : "#8089a1";
      ctx.font = "600 11.5px 'Segoe UI', sans-serif";
      ctx.fillText(fitText(`Nanoleaf: ${node.label}`, bw - 16 - tagW), bx + 8, by + 16);
      const panels = node.raw.panels || [];
      for (let pi = 0; pi < panels.length; pi++) {
        const p = panels[pi];
        const px = bx + 14 + p.x * (bw - 28);
        const py = by + 26 + p.y * (bh - 36);
        const rgb = node.enabled && cols[pi] ? cols[pi] : null;
        const r = rgb ? rgb[0] : 38;
        const g = rgb ? rgb[1] : 42;
        const b = rgb ? rgb[2] : 50;
        const lum = r + g + b;
        glowFill(px, py, 6, r, g, b, lum, node.enabled);
      }
      ctx.restore();
      roomNodeRects.push({ ...node, x: bx, y: by, w: bw, h: bh });
    } else if (node.nodeType === "wled" || node.nodeType === "openrgb") {
      const bw = 156, bh = 58;
      const { x: bx, y: by } = roomNodeBox(node, bw, bh, W, H);
      ctx.save();
      drawCardBase(bx, by, bw, bh, 10, isSel, !node.enabled);
      const tagW = drawNodeAnchorTag(node, bx, by, bw);

      ctx.fillStyle = node.enabled ? "#eef1fa" : "#8089a1";
      ctx.font = "600 11.5px 'Segoe UI', sans-serif";
      ctx.fillText(fitText(node.label, bw - 20 - tagW), bx + 10, by + 17);
      ctx.fillStyle = "#98a2bd";
      ctx.font = "11px 'Segoe UI', sans-serif";
      const kindLabel = node.nodeType === "wled" ? "WLED" : "OpenRGB";
      const subTxt = node.enabled
        ? `${kindLabel} · ${node.raw.led_count || 60} LEDs · ${Math.round(pos[0] * 100)}%/${Math.round(pos[1] * 100)}%`
        : `${kindLabel} · Aus`;
      ctx.fillText(fitText(subTxt, bw - 20), bx + 10, by + 31);

      const dotCount = 10;
      for (let di = 0; di < dotCount; di++) {
        const dx = bx + 14 + (di / (dotCount - 1)) * (bw - 28);
        const dy = by + 44;
        const ci = cols.length > 0 ? Math.min(cols.length - 1, Math.floor((di / dotCount) * cols.length)) : -1;
        const rgb = node.enabled && ci >= 0 ? cols[ci] : null;
        const r = rgb ? rgb[0] : 38;
        const g = rgb ? rgb[1] : 42;
        const b = rgb ? rgb[2] : 50;
        const lum = r + g + b;
        glowFill(dx, dy, 4, r, g, b, lum, node.enabled);
      }
      ctx.restore();
      roomNodeRects.push({ ...node, x: bx, y: by, w: bw, h: bh });
    } else {
      const bw = 148, bh = 54;
      const { x: bx, y: by } = roomNodeBox(node, bw, bh, W, H);
      const rgb = node.enabled && cols[0] ? cols[0] : null;
      const r = rgb ? rgb[0] : 38;
      const g = rgb ? rgb[1] : 42;
      const b = rgb ? rgb[2] : 50;
      const lum = r + g + b;

      ctx.save();
      drawCardBase(bx, by, bw, bh, 10, isSel, !node.enabled);
      const tagW = drawNodeAnchorTag(node, bx, by, bw);

      // Glühender Leuchten-Punkt
      const lx = bx + 20;
      const ly = by + bh / 2;
      ctx.save();
      glowFill(lx, ly, 8.5, r, g, b, lum, node.enabled);
      ctx.beginPath();
      ctx.arc(lx, ly, 8.5, 0, Math.PI * 2);
      ctx.strokeStyle = node.enabled ? "rgba(255,255,255,0.28)" : "#363c50";
      ctx.lineWidth = 1;
      ctx.stroke();
      ctx.restore();

      ctx.fillStyle = node.enabled ? "#eef1fa" : "#8089a1";
      ctx.font = "600 11.5px 'Segoe UI', sans-serif";
      ctx.fillText(fitText(node.label, bw - 44 - tagW), bx + 36, by + 23);

      ctx.fillStyle = "#98a2bd";
      ctx.font = "11px 'Segoe UI', sans-serif";
      const prefix = node.nodeType === "ha" ? "HA" : "Yeelight";
      const subTxt = node.enabled
        ? `${prefix} · ${Math.round(pos[0] * 100)}% / ${Math.round(pos[1] * 100)}%`
        : `${prefix} · Aus`;
      ctx.fillText(fitText(subTxt, bw - 44), bx + 36, by + 38);
      ctx.restore();
      roomNodeRects.push({ ...node, x: bx, y: by, w: bw, h: bh });
    }
  }

  // Beim Ziehen: Hinweis, woran die Karte andockt
  if (dockTargetNow) {
    const dr = dragState.type === "card"
      ? deviceRects.find((r) => r.id === dragState.id)
      : roomNodeRects.find((n) => n.nodeType === dragState.nodeType && n.index === dragState.index);
    if (dr) {
      const text = uiLang === "en" ? `Docks to: ${anchorLabel(dockTargetNow)}` : `Dockt an: ${anchorLabel(dockTargetNow)}`;
      ctx.save();
      ctx.font = "600 10.5px 'Segoe UI', sans-serif";
      const tw = Math.ceil(ctx.measureText(text).width) + 16;
      const tx = Math.max(6, Math.min(W - tw - 6, dr.x + dr.w / 2 - tw / 2));
      const ty = dr.y > 34 ? dr.y - 28 : dr.y + dr.h + 8;
      const col = ANCHOR_LABELS[dockTargetNow].color;
      ctx.fillStyle = "rgba(11, 14, 20, 0.94)";
      ctx.strokeStyle = col;
      ctx.lineWidth = 1.2;
      roundRect(ctx, tx, ty, tw, 20, 10);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = col;
      ctx.fillText(text, tx + 8, ty + 14);
      ctx.restore();
    }
  }

  // Auswahlrechteck
  if (dragState && dragState.type === "marquee") {
    const x = Math.min(dragState.x0, dragState.x1);
    const y = Math.min(dragState.y0, dragState.y1);
    const w = Math.abs(dragState.x1 - dragState.x0);
    const h = Math.abs(dragState.y1 - dragState.y0);
    ctx.fillStyle = "rgba(255, 255, 255, 0.06)";
    ctx.strokeStyle = "rgba(236, 239, 244, 0.7)";
    ctx.lineWidth = 1 / cam.zoom;
    ctx.fillRect(x, y, w, h);
    ctx.strokeRect(x, y, w, h);
  }

  ctx.restore();
  scheduleDraw();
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
  return [(e.clientX - r.left - cam.panX) / cam.zoom, (e.clientY - r.top - cam.panY) / cam.zoom];
}

canvas.addEventListener("wheel", (e) => {
  e.preventDefault();
  const r = canvas.getBoundingClientRect();
  const sx = e.clientX - r.left;
  const sy = e.clientY - r.top;
  const factor = e.deltaY < 0 ? 1.1 : 0.91;
  const nextZoom = Math.max(0.65, Math.min(2.4, cam.zoom * factor));
  cam.panX = sx - ((sx - cam.panX) / cam.zoom) * nextZoom;
  cam.panY = sy - ((sy - cam.panY) / cam.zoom) * nextZoom;
  cam.zoom = nextZoom;
  document.getElementById("btn-zoom-reset").textContent = `${Math.round(cam.zoom * 100)}%`;
}, { passive: false });

function updateCanvasCursor() {
  const isPanning = Boolean(dragState && dragState.type === "pan");
  canvas.classList.toggle("pan-ready", spacePanActive && !isPanning);
  canvas.classList.toggle("panning", isPanning);
  document.body.classList.toggle("canvas-panning", isPanning);
}

function isEditableTarget(el) {
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = el.tagName || "";
  if (tag === "TEXTAREA" || tag === "SELECT") return true;
  if (tag === "INPUT") {
    const t = (el.type || "text").toLowerCase();
    return !["range", "checkbox", "radio", "color", "button", "submit", "reset"].includes(t);
  }
  return false;
}

canvas.addEventListener("mousedown", (e) => {
  if (e.button === 1 || (e.button === 0 && spacePanActive)) {
    e.preventDefault();
    dragState = { type: "pan", sx: e.clientX - cam.panX, sy: e.clientY - cam.panY };
    updateCanvasCursor();
    return;
  }
  const [mx, my] = canvasCoords(e);

  if (showChassis && chassisHandleRect && interactionMode === "move" && !e.shiftKey) {
    if (
      mx >= chassisHandleRect.x &&
      mx <= chassisHandleRect.x + chassisHandleRect.w &&
      my >= chassisHandleRect.y &&
      my <= chassisHandleRect.y + chassisHandleRect.h
    ) {
      dragState = { type: "chassisResize", startBounds: { ...chassisBoundsCache } };
      canvas.style.cursor = "nwse-resize";
      return;
    }
  }

  if (screenHandleRect && interactionMode === "move" && !e.shiftKey) {
    if (
      mx >= screenHandleRect.x &&
      mx <= screenHandleRect.x + screenHandleRect.w &&
      my >= screenHandleRect.y &&
      my <= screenHandleRect.y + screenHandleRect.h
    ) {
      dragState = { type: "screenResize", startBounds: { ...screenBoundsCache } };
      canvas.style.cursor = "nwse-resize";
      return;
    }
  }

  for (let ri = roomNodeRects.length - 1; ri >= 0; ri--) {
    const nr = roomNodeRects[ri];
    if (mx >= nr.x && mx <= nr.x + nr.w && my >= nr.y && my <= nr.y + nr.h) {
      scope = { kind: "smarthome", nodeType: nr.nodeType, index: nr.index };
      if (interactionMode === "move" && !e.shiftKey) {
        dragState = { type: "roomNode", nodeType: nr.nodeType, index: nr.index, ox: mx - nr.x, oy: my - nr.y, w: nr.w, h: nr.h, anchor: getNodeAnchor(nr), dock: getNodeAnchor(nr) };
      }
      renderAll();
      return;
    }
  }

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

  if (interactionMode === "move" && !e.shiftKey) {
    for (let di = deviceRects.length - 1; di >= 0; di--) {
      const dr = deviceRects[di];
      if (mx >= dr.x && mx <= dr.x + dr.w && my >= dr.y && my <= dr.y + dr.h) {
        pushUndoSnapshot(activeProfile());
        if (e.ctrlKey || e.metaKey) {
          if (selectedDeviceIds.size === 0 && (scope.kind === "device" || scope.kind === "leds") && scope.id) {
            selectedDeviceIds.add(scope.id);
          }
          if (selectedDeviceIds.has(dr.id)) selectedDeviceIds.delete(dr.id);
          else selectedDeviceIds.add(dr.id);
          lastClickedDeviceId = dr.id;
          scope = selectedDeviceIds.size > 1
            ? { kind: "devices" }
            : selectedDeviceIds.size === 1
            ? { kind: "device", id: Array.from(selectedDeviceIds)[0] }
            : { kind: "global" };
          renderAll();
          return;
        }
        if (!(selectedDeviceIds.has(dr.id) && selectedDeviceIds.size > 1)) {
          selectedDeviceIds = new Set([dr.id]);
          lastClickedDeviceId = dr.id;
          scope = { kind: "device", id: dr.id };
        }
        const multiStart = {};
        for (const id of selectedDeviceIds) {
          const r = deviceRects.find((x) => x.id === id);
          const d = devices.find((x) => x.id === id);
          if (r && d) multiStart[id] = { cx: r.x + r.w / 2, cy: r.y + r.h / 2, w: r.w, h: r.h, anchor: getDeviceAnchor(d) };
        }
        dragState = {
          type: "card",
          id: dr.id,
          mx0: mx,
          my0: my,
          multiStart,
          dock: multiStart[dr.id]?.anchor || null,
        };
        renderAll();
        return;
      }
    }
    if (isOnChassisMoveZone(mx, my)) {
      dragState = {
        type: "chassisMove",
        ox: mx - chassisBoundsCache.x,
        oy: my - chassisBoundsCache.y,
        w: chassisBoundsCache.w,
        h: chassisBoundsCache.h,
      };
      canvas.style.cursor = "grabbing";
      return;
    }
    if (screenBoundsCache && mx >= screenBoundsCache.x && mx <= screenBoundsCache.x + screenBoundsCache.w && my >= screenBoundsCache.y && my <= screenBoundsCache.y + screenBoundsCache.h) {
      dragState = {
        type: "screenMove",
        ox: mx - screenBoundsCache.x,
        oy: my - screenBoundsCache.y,
        w: screenBoundsCache.w,
        h: screenBoundsCache.h,
      };
      canvas.style.cursor = "grabbing";
      return;
    }
  }

  dragState = { type: "marquee", x0: mx, y0: my, x1: mx, y1: my, additive: e.shiftKey || e.ctrlKey };
});

// Canvas-Kontextmenü (Rechtsklick auf Geräte-Karten)
const ctxMenu = document.getElementById("context-menu");
window.addEventListener("click", () => ctxMenu.classList.add("hidden"));
canvas.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  const [mx, my] = canvasCoords(e);

  let hitRoom = null;
  for (let ri = roomNodeRects.length - 1; ri >= 0; ri--) {
    const nr = roomNodeRects[ri];
    if (mx >= nr.x && mx <= nr.x + nr.w && my >= nr.y && my <= nr.y + nr.h) {
      hitRoom = nr;
      break;
    }
  }
  if (hitRoom) {
    ctxMenu.innerHTML = `<div class="ctx-head">${escHtml(hitRoom.label)}</div>`;
    const addRoomItem = (label, fn) => {
      const b = document.createElement("button");
      b.className = "ctx-item";
      b.textContent = label;
      b.onclick = async () => {
        ctxMenu.classList.add("hidden");
        await fn();
      };
      ctxMenu.appendChild(b);
    };
    addRoomItem(hitRoom.enabled ? "Leuchte deaktivieren" : "Leuchte aktivieren", async () => {
      hitRoom.raw.enabled = !hitRoom.enabled;
      await saveRoomTarget(hitRoom.nodeType);
      renderAll();
    });
    addRoomItem("Position zentrieren (50% / 50%)", async () => {
      hitRoom.raw.sample_pos = [0.5, 0.5];
      await saveRoomTarget(hitRoom.nodeType);
      renderAll();
    });
    const nodeAnchor = getNodeAnchor(hitRoom);
    const nodeAnchorHead = document.createElement("div");
    nodeAnchorHead.className = "ctx-head";
    nodeAnchorHead.style.marginTop = "4px";
    nodeAnchorHead.textContent = "Verankern an";
    ctxMenu.appendChild(nodeAnchorHead);
    for (const a of ["pc", "screen", "room"]) {
      if (a === "pc" && !showChassis && nodeAnchor !== "pc") continue;
      if (a === "screen" && !isScreenVisible() && nodeAnchor !== "screen") continue;
      addRoomItem(`${a === nodeAnchor ? "✓ " : ""}${anchorLabel(a)}`, () => setNodeAnchor(hitRoom, a));
    }
    addRoomItem("Smart-Home-Einstellungen", async () => {
      settingsTab = hitRoom.nodeType === "nanoleaf" ? "nanoleaf" : "smarthome";
      openSettingsModal();
    });
    addRoomItem("Entfernen", async () => {
      if (hitRoom.nodeType === "ha") store.smarthome.ha_entities.splice(hitRoom.index, 1);
      else if (hitRoom.nodeType === "yeelight") store.smarthome.yeelights.splice(hitRoom.index, 1);
      else if (hitRoom.nodeType === "wled") store.smarthome.wleds.splice(hitRoom.index, 1);
      else if (hitRoom.nodeType === "openrgb") store.smarthome.openrgb_nodes.splice(hitRoom.index, 1);
      else if (hitRoom.nodeType === "nanoleaf") store.nanoleaf.devices.splice(hitRoom.index, 1);
      if (scope.kind === "smarthome") scope = { kind: "global" };
      await saveRoomTarget(hitRoom.nodeType);
      renderAll();
    });
    ctxMenu.style.left = `${Math.min(e.clientX, window.innerWidth - 200)}px`;
    ctxMenu.style.top = `${Math.min(e.clientY, window.innerHeight - 300)}px`;
    ctxMenu.classList.remove("hidden");
    return;
  }

  let hit = null;
  for (let di = deviceRects.length - 1; di >= 0; di--) {
    const dr = deviceRects[di];
    if (mx >= dr.x && mx <= dr.x + dr.w && my >= dr.y && my <= dr.y + dr.h) {
      hit = devices.find((d) => d.id === dr.id);
      break;
    }
  }
  if (!hit) {
    ctxMenu.classList.add("hidden");
    return;
  }
  const dcfg = deviceConfig(hit.id);
  ctxMenu.innerHTML = `<div class="ctx-head">${escHtml(hit.label)}</div>`;
  const addItem = (label, fn) => {
    const b = document.createElement("button");
    b.className = "ctx-item";
    b.textContent = label;
    b.onclick = async () => {
      ctxMenu.classList.add("hidden");
      await fn();
    };
    ctxMenu.appendChild(b);
  };
  addItem(dcfg.enabled ? "Gerät ausschalten" : "Gerät einschalten", async () => {
    pushUndoSnapshot(activeProfile());
    store = await invoke("set_device_settings", { deviceId: hit.id, enabled: !dcfg.enabled });
    renderAll();
  });
  addItem("Umbenennen …", async () => {
    const name = await openModal(`Neuer Name für „${hit.label}“`, hit.label);
    if (!name) return;
    store = await invoke("set_device_name", { deviceId: hit.id, name });
    devices = await invoke("get_devices");
    renderAll();
  });
  if (store.device_names && store.device_names[hit.id]) {
    addItem("Originalnamen wiederherstellen", async () => {
      store = await invoke("set_device_name", { deviceId: hit.id, name: "" });
      devices = await invoke("get_devices");
      renderAll();
    });
  }
  addItem("Gerät entfernen", async () => {
    const ok = await confirmModal("Gerät entfernen?", `„${hit.label}“ wirklich löschen? Über „Hardware erkennen“ wieder hinzufügbar, sofern angeschlossen.`, "Entfernen");
    if (!ok) return;
    store = await invoke("set_device_hidden", { deviceId: hit.id, hidden: true });
    devices = await invoke("get_devices");
    if (scope.kind === "device" && scope.id === hit.id) scope = { kind: "global" };
    renderAll();
  });
  addItem("Identifizieren (LED-Blitz)", async () => {
    for (let i = 0; i < Math.min(hit.led_count, 8); i++) {
      invoke("flash_led", { deviceId: hit.id, ledIndex: i });
    }
    toast(`${hit.label} blinkt kurz auf`);
  });
  if (dcfg.override_effect) {
    addItem("Global-Effekt übernehmen", async () => {
      pushUndoSnapshot(activeProfile());
      store = await invoke("set_device_settings", { deviceId: hit.id, clearOverride: true });
      renderAll();
    });
    addItem("Effekt auf Global anwenden", async () => {
      pushUndoSnapshot(activeProfile());
      store = await invoke("set_global_effect", { effect: dcfg.override_effect });
      store = await invoke("set_device_settings", { deviceId: hit.id, clearOverride: true });
      renderAll();
      toast("Effekt global übernommen");
    });
  }
  // Verankerung: Das Gerät wandert mit PC-Gehäuse bzw. Monitor mit
  const anchorTargets = selectedDeviceIds.size > 1 && selectedDeviceIds.has(hit.id) ? Array.from(selectedDeviceIds) : [hit.id];
  const curAnchor = getDeviceAnchor(hit);
  const anchorHead = document.createElement("div");
  anchorHead.className = "ctx-head";
  anchorHead.style.marginTop = "4px";
  anchorHead.textContent = anchorTargets.length > 1 ? `${anchorTargets.length} Geräte verankern an` : "Verankern an";
  ctxMenu.appendChild(anchorHead);
  for (const a of ["pc", "screen", "room"]) {
    if (a === "pc" && !showChassis && curAnchor !== "pc") continue;
    if (a === "screen" && !isScreenVisible() && curAnchor !== "screen") continue;
    addItem(`${a === curAnchor && anchorTargets.length === 1 ? "✓ " : ""}${anchorLabel(a)}`, () => setDevicesAnchor(anchorTargets, a));
  }
  ctxMenu.style.left = `${Math.min(e.clientX, window.innerWidth - 200)}px`;
  ctxMenu.style.top = `${Math.min(e.clientY, window.innerHeight - 330)}px`;
  ctxMenu.classList.remove("hidden");
});

// Verankert Geräte an einem Bereich und behält ihre sichtbare Position bei
async function setDevicesAnchor(ids, anchor) {
  const W = wrap.clientWidth;
  const H = wrap.clientHeight;
  const ar = anchorRect(anchor, W, H);
  pushUndoSnapshot(activeProfile());
  let n = 0;
  for (const id of ids) {
    const r = deviceRects.find((x) => x.id === id);
    if (!r) continue;
    const pos = [(r.x + r.w / 2 - ar.x) / ar.w, (r.y + r.h / 2 - ar.y) / ar.h];
    store = await invoke("set_device_settings", { deviceId: id, canvasPos: pos, anchor });
    n++;
  }
  renderAll();
  if (n > 0) toast(n > 1 ? `${n} Geräte verankert: ${anchorLabel(anchor)}` : `Verankert: ${anchorLabel(anchor)}`);
}

const deviceListEl = document.getElementById("device-list");

function clearListDragUi() {
  document.body.classList.remove("list-reordering");
  deviceListEl.querySelectorAll(".reordering, .drag-over-top, .drag-over-bottom").forEach((el) => {
    el.classList.remove("reordering", "drag-over-top", "drag-over-bottom");
  });
  document.querySelectorAll(".group-card.drop-target, #btn-global-scope.drop-target").forEach((el) => {
    el.classList.remove("drop-target");
  });
}

deviceListEl.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  if (e.target.closest("input, label.switch, button, select, textarea")) return;
  const card = e.target.closest(".dev-card[data-order-key]");
  if (!card) return;
  const key = card.dataset.orderKey;
  const group = card.dataset.orderGroup;
  const dragIds =
    group === "hardware" && selectedDeviceIds.size > 1 && selectedDeviceIds.has(key)
      ? Array.from(selectedDeviceIds)
      : [key];
  listDrag = {
    card,
    key,
    group,
    dragIds,
    startX: e.clientX,
    startY: e.clientY,
    active: false,
    targetCard: null,
    placeAfter: false,
  };
});

deviceListEl.addEventListener("click", (e) => {
  if (suppressNextListClick) {
    e.stopPropagation();
    e.preventDefault();
    suppressNextListClick = false;
  }
}, true);

window.addEventListener("mousemove", (e) => {
  if (listDrag) {
    if (!listDrag.active) {
      if (Math.hypot(e.clientX - listDrag.startX, e.clientY - listDrag.startY) < 5) return;
      listDrag.active = true;
      for (const id of listDrag.dragIds || [listDrag.key]) {
        const el = deviceListEl.querySelector(`.dev-card[data-order-key="${CSS.escape(id)}"]`);
        if (el) el.classList.add("reordering");
      }
      document.body.classList.add("list-reordering");
    }

    const scrollBox = deviceListEl.closest(".section.flex-fill");
    if (scrollBox) {
      const sb = scrollBox.getBoundingClientRect();
      if (e.clientY < sb.top + 28) scrollBox.scrollTop -= 8;
      else if (e.clientY > sb.bottom - 28) scrollBox.scrollTop += 8;
    }

    const cards = Array.from(deviceListEl.querySelectorAll(`.dev-card[data-order-group="${listDrag.group}"]`));
    cards.forEach((c) => c.classList.remove("drag-over-top", "drag-over-bottom"));
    document.querySelectorAll(".group-card.drop-target, #btn-global-scope.drop-target").forEach((el) => el.classList.remove("drop-target"));
    listDrag.targetCard = null;
    listDrag.targetGroup = null;
    listDrag.targetGlobal = false;

    // Prüfen, ob über eine Gruppen-Karte (oder Global-Button) gezogen wird
    if (listDrag.group === "hardware" || listDrag.group === "room") {
      const under = document.elementFromPoint(e.clientX, e.clientY);
      const grpCard = under && under.closest(".group-card[data-group-name]");
      if (grpCard) {
        grpCard.classList.add("drop-target");
        listDrag.targetGroup = grpCard.dataset.groupName;
        return;
      }
      const globalBtn = under && under.closest("#btn-global-scope");
      const hasGroup =
        listDrag.group === "hardware"
          ? Boolean(deviceConfig(listDrag.key).group)
          : Boolean(getRoomNodes().find((n) => n.previewKey === listDrag.key)?.group);
      if (globalBtn && hasGroup) {
        globalBtn.classList.add("drop-target");
        listDrag.targetGlobal = true;
        return;
      }
    }

    if (cards.length > 1) {
      let target = cards[cards.length - 1];
      let placeAfter = true;
      for (const c of cards) {
        const r = c.getBoundingClientRect();
        if (e.clientY < r.top + r.height / 2) {
          target = c;
          placeAfter = false;
          break;
        }
      }
      const dragIdx = cards.indexOf(listDrag.card);
      const targetIdx = cards.indexOf(target);
      const isNoOp = target === listDrag.card || (!placeAfter && targetIdx === dragIdx + 1) || (placeAfter && targetIdx === dragIdx - 1);
      if (!isNoOp) {
        target.classList.add(placeAfter ? "drag-over-bottom" : "drag-over-top");
        listDrag.targetCard = target;
        listDrag.placeAfter = placeAfter;
      }
    }
    return;
  }

  if (dragState && dragState.type === "pan") {
    cam.panX = e.clientX - dragState.sx;
    cam.panY = e.clientY - dragState.sy;
    return;
  }

  const [mx, my] = canvasCoords(e);

  if (!dragState) {
    const onChassisHandle = showChassis && chassisHandleRect && interactionMode === "move" &&
      mx >= chassisHandleRect.x && mx <= chassisHandleRect.x + chassisHandleRect.w &&
      my >= chassisHandleRect.y && my <= chassisHandleRect.y + chassisHandleRect.h;
    const onScreenHandle = screenHandleRect && interactionMode === "move" &&
      mx >= screenHandleRect.x && mx <= screenHandleRect.x + screenHandleRect.w &&
      my >= screenHandleRect.y && my <= screenHandleRect.y + screenHandleRect.h;
    const onChassisMove = !onChassisHandle && !onScreenHandle && interactionMode === "move" && isOnChassisMoveZone(mx, my);
    const onScreenMove = !onChassisHandle && !onScreenHandle && !onChassisMove && interactionMode === "move" &&
      screenBoundsCache && mx >= screenBoundsCache.x && mx <= screenBoundsCache.x + screenBoundsCache.w &&
      my >= screenBoundsCache.y && my <= screenBoundsCache.y + screenBoundsCache.h;
    canvas.style.cursor = (onChassisHandle || onScreenHandle) ? "nwse-resize" : (onChassisMove || onScreenMove) ? "move" : "";
    if (hoverTestEnabled && !spacePanActive && !onChassisHandle && !onScreenHandle && !onChassisMove && !onScreenMove) {
      for (let di = deviceRects.length - 1; di >= 0; di--) {
        const dr = deviceRects[di];
        for (const led of dr.leds) {
          if (Math.hypot(mx - led.cx, my - led.cy) <= led.r) {
            const k = `${dr.id}:${led.idx}`;
            const now = performance.now();
            if (k !== lastFlashedKey || now - lastFlashAt > 250) {
              lastFlashedKey = k;
              lastFlashAt = now;
              invoke("flash_led", { deviceId: dr.id, ledIndex: led.idx });
            }
            return;
          }
        }
      }
    }
    return;
  }

  if (dragState.type === "chassisResize") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const cb = dragState.startBounds;
    const nw = Math.max(CHASSIS_MIN_W, Math.min(W - cb.x - 12, mx - cb.x));
    const nh = Math.max(CHASSIS_MIN_H, Math.min(H - cb.y - 12, my - cb.y));
    if (store) {
      store.chassis_box = [
        Number(((cb.x + nw / 2) / W).toFixed(3)),
        Number(((cb.y + nh / 2) / H).toFixed(3)),
        Number((nw / W).toFixed(3)),
        Number((nh / H).toFixed(3)),
      ];
    }
    return;
  }

  if (dragState.type === "chassisMove") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const nxPx = Math.max(12, Math.min(W - dragState.w - 12, mx - dragState.ox));
    const nyPx = Math.max(12, Math.min(H - dragState.h - 12, my - dragState.oy));
    if (store) {
      store.chassis_box = [
        Number(((nxPx + dragState.w / 2) / W).toFixed(3)),
        Number(((nyPx + dragState.h / 2) / H).toFixed(3)),
        Number((dragState.w / W).toFixed(3)),
        Number((dragState.h / H).toFixed(3)),
      ];
    }
    return;
  }

  if (dragState.type === "screenMove") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const nxPx = Math.max(14, Math.min(W - dragState.w - 14, mx - dragState.ox));
    const nyPx = Math.max(28, Math.min(H - dragState.h - 18, my - dragState.oy));
    if (store) {
      store.screen_box = [
        Number(((nxPx + dragState.w / 2) / W).toFixed(3)),
        Number(((nyPx + dragState.h / 2) / H).toFixed(3)),
        Number((dragState.w / W).toFixed(3)),
        Number((dragState.h / H).toFixed(3)),
      ];
    }
    return;
  }

  if (dragState.type === "screenResize") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const sb = dragState.startBounds;
    const nw = Math.max(120, Math.min(W - sb.x - 14, mx - sb.x));
    const nh = Math.max(72, Math.min(H - sb.y - 18, my - sb.y));
    if (store) {
      store.screen_box = [
        Number(((sb.x + nw / 2) / W).toFixed(3)),
        Number(((sb.y + nh / 2) / H).toFixed(3)),
        Number((nw / W).toFixed(3)),
        Number((nh / H).toFixed(3)),
      ];
    }
    return;
  }

  if (dragState.type === "card") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const hasRoom = hasSurroundingRoom(getRoomNodes());
    const starts = dragState.multiStart;
    const prim = starts[dragState.id];
    if (!prim) return;
    let ddx = mx - dragState.mx0;
    let ddy = my - dragState.my0;
    snapGuides = { x: null, y: null, px: true };
    if (snapEnabled) {
      const SNAP_PX = 12;
      let bestX = SNAP_PX;
      let bestY = SNAP_PX;
      for (const r of [...deviceRects, ...roomNodeRects]) {
        if (starts[r.id]) continue;
        const ox = r.x + r.w / 2;
        const oy = r.y + r.h / 2;
        const dxAbs = Math.abs(prim.cx + ddx - ox);
        const dyAbs = Math.abs(prim.cy + ddy - oy);
        if (dxAbs < bestX) {
          bestX = dxAbs;
          snapGuides.x = ox;
        }
        if (dyAbs < bestY) {
          bestY = dyAbs;
          snapGuides.y = oy;
        }
      }
      if (snapGuides.x !== null) ddx = snapGuides.x - prim.cx;
      if (snapGuides.y !== null) ddy = snapGuides.y - prim.cy;
    }
    const prof = activeProfile();
    for (const [id, s] of Object.entries(starts)) {
      const lim = deviceCenterLimits(W, H, s.w, s.h, hasRoom);
      const ncx = Math.max(lim.minX, Math.min(lim.maxX, s.cx + ddx));
      const ncy = Math.max(lim.minY, Math.min(lim.maxY, s.cy + ddy));
      const anchor = dockTarget(ncx, ncy, s.anchor, W, H);
      const ar = anchorRect(anchor, W, H);
      if (!prof.devices[id]) prof.devices[id] = deviceConfig(id);
      prof.devices[id].canvas_pos = [(ncx - ar.x) / ar.w, (ncy - ar.y) / ar.h];
      prof.devices[id].anchor = anchor;
      if (id === dragState.id) dragState.dock = anchor;
    }
  } else if (dragState.type === "roomNode") {
    const W = wrap.clientWidth;
    const H = wrap.clientHeight;
    const bw = dragState.w;
    const bh = dragState.h;
    let nx = Math.max(12, Math.min(W - bw - 12, mx - dragState.ox));
    let ny = Math.max(12, Math.min(H - bh - 12, my - dragState.oy));
    snapGuides = { x: null, y: null, px: true };
    if (snapEnabled) {
      const SNAP_PX = 12;
      let bestX = SNAP_PX;
      let bestY = SNAP_PX;
      const cx0 = nx + bw / 2;
      const cy0 = ny + bh / 2;
      const others = [
        ...deviceRects,
        ...roomNodeRects.filter((n) => !(n.nodeType === dragState.nodeType && n.index === dragState.index)),
      ];
      for (const r of others) {
        const ox = r.x + r.w / 2;
        const oy = r.y + r.h / 2;
        if (Math.abs(cx0 - ox) < bestX) {
          bestX = Math.abs(cx0 - ox);
          snapGuides.x = ox;
        }
        if (Math.abs(cy0 - oy) < bestY) {
          bestY = Math.abs(cy0 - oy);
          snapGuides.y = oy;
        }
      }
      if (snapGuides.x !== null) nx = Math.max(12, Math.min(W - bw - 12, snapGuides.x - bw / 2));
      if (snapGuides.y !== null) ny = Math.max(12, Math.min(H - bh - 12, snapGuides.y - bh / 2));
    }
    const target = getRoomNodes().find((n) => n.nodeType === dragState.nodeType && n.index === dragState.index);
    if (target) {
      const anchor = dockTarget(nx + bw / 2, ny + bh / 2, dragState.anchor, W, H);
      dragState.dock = anchor;
      target.raw.anchor = anchor;
      target.raw.sample_pos = roomNodePos(anchor, nx, ny, bw, bh, W, H);
    }
  } else if (dragState.type === "marquee") {
    dragState.x1 = mx;
    dragState.y1 = my;
  }
});

window.addEventListener("mouseup", async () => {
  if (listDrag) {
    const st = listDrag;
    listDrag = null;
    if (st.active) {
      suppressNextListClick = true;
      setTimeout(() => { suppressNextListClick = false; }, 50);
      clearListDragUi();
      if (st.targetGroup && (st.group === "hardware" || st.group === "room")) {
        try {
          if (st.group === "hardware") {
            pushUndoSnapshot(activeProfile());
            const ids = st.dragIds && st.dragIds.length > 0 ? st.dragIds : [st.key];
            for (const id of ids) {
              store = await invoke("set_device_settings", { deviceId: id, group: st.targetGroup });
            }
            renderAll();
            if (ids.length > 1) {
              toast(`${ids.length} Geräte → Gruppe "${st.targetGroup}"`);
            } else {
              const devLbl = devices.find((d) => d.id === ids[0])?.label || ids[0];
              toast(`${devLbl} → Gruppe "${st.targetGroup}"`);
            }
          } else {
            const rn = getRoomNodes().find((n) => n.previewKey === st.key);
            if (rn) {
              rn.raw.group = st.targetGroup;
              await saveRoomTarget(rn.nodeType);
              renderAll();
              toast(`${rn.label} → Gruppe "${st.targetGroup}"`);
            }
          }
        } catch (err) {
          toast(String(err), "err");
        }
        return;
      }
      if (st.targetGlobal && (st.group === "hardware" || st.group === "room")) {
        try {
          if (st.group === "hardware") {
            pushUndoSnapshot(activeProfile());
            const ids = st.dragIds && st.dragIds.length > 0 ? st.dragIds : [st.key];
            for (const id of ids) {
              store = await invoke("set_device_settings", { deviceId: id, group: "" });
            }
            renderAll();
            if (ids.length > 1) {
              toast(`${ids.length} Geräte aus Gruppe entfernt`);
            } else {
              const devLbl = devices.find((d) => d.id === ids[0])?.label || ids[0];
              toast(`${devLbl} aus Gruppe entfernt`);
            }
          } else {
            const rn = getRoomNodes().find((n) => n.previewKey === st.key);
            if (rn) {
              rn.raw.group = "";
              await saveRoomTarget(rn.nodeType);
              renderAll();
              toast(`${rn.label} aus Gruppe entfernt`);
            }
          }
        } catch (err) {
          toast(String(err), "err");
        }
        return;
      }
      if (st.targetCard && st.targetCard !== st.card && store) {
        const visibleKeys = st.group === "hardware"
          ? getOrderedDevices().map((d) => d.id)
          : getRoomNodes().map((n) => n.previewKey);
        const fromIdx = visibleKeys.indexOf(st.key);
        if (fromIdx !== -1) {
          visibleKeys.splice(fromIdx, 1);
          const tIdx = visibleKeys.indexOf(st.targetCard.dataset.orderKey);
          if (tIdx !== -1) {
            visibleKeys.splice(st.placeAfter ? tIdx + 1 : tIdx, 0, st.key);
            const visibleSet = new Set(visibleKeys);
            const rest = (store.device_order || []).filter((k) => !visibleSet.has(k));
            const nextOrder = st.group === "hardware" ? [...visibleKeys, ...rest] : [...rest, ...visibleKeys];
            store.device_order = nextOrder;
            renderSidebarLeft();
            try {
              store = await invoke("set_device_order", { deviceOrder: nextOrder });
            } catch (err) {
              toast(String(err), "err");
            }
          }
        }
      }
    }
    return;
  }

  if (!dragState) return;
  const st = dragState;
  dragState = null;
  snapGuides = { x: null, y: null };
  if (st.type === "pan") {
    updateCanvasCursor();
    return;
  }
  canvas.style.cursor = "";

  if (st.type === "chassisResize") {
    if (store) {
      store = await invoke("set_chassis_box", { chassisBox: store.chassis_box ?? null });
    }
    return;
  }

  if (st.type === "chassisMove") {
    if (store) {
      store = await invoke("set_chassis_box", { chassisBox: store.chassis_box ?? null });
    }
    return;
  }

  if (st.type === "screenMove" || st.type === "screenResize") {
    if (store && store.screen_box) {
      store = await invoke("set_screen_box", { screenBox: store.screen_box });
    }
    return;
  }

  if (st.type === "card") {
    const idsToSave = st.multiStart && Object.keys(st.multiStart).length > 1 ? Object.keys(st.multiStart) : [st.id];
    for (const id of idsToSave) {
      const cfg = deviceConfig(id);
      if (cfg.canvas_pos) {
        store = await invoke("set_device_settings", { deviceId: id, canvasPos: cfg.canvas_pos, anchor: cfg.anchor || "" });
      }
    }
  } else if (st.type === "roomNode") {
    await saveRoomTarget(st.nodeType);
    renderSidebarLeft();
    if (scope.kind === "smarthome" && scope.nodeType === st.nodeType && scope.index === st.index) {
      renderInspector();
    }
  } else if (st.type === "marquee") {
    const xMin = Math.min(st.x0, st.x1);
    const xMax = Math.max(st.x0, st.x1);
    const yMin = Math.min(st.y0, st.y1);
    const yMax = Math.max(st.y0, st.y1);
    if (xMax - xMin > 6 || yMax - yMin > 6) {
      if (interactionMode === "move") {
        const hits = deviceRects
          .filter((dr) => dr.x + dr.w >= xMin && dr.x <= xMax && dr.y + dr.h >= yMin && dr.y <= yMax)
          .map((dr) => dr.id);
        if (hits.length > 0) {
          if (!st.additive) selectedDeviceIds.clear();
          hits.forEach((id) => selectedDeviceIds.add(id));
          lastClickedDeviceId = hits[hits.length - 1];
          scope = selectedDeviceIds.size > 1
            ? { kind: "devices" }
            : { kind: "device", id: Array.from(selectedDeviceIds)[0] };
          renderAll();
        } else if (!st.additive) {
          selectedDeviceIds.clear();
          scope = { kind: "global" };
          renderAll();
        }
      } else {
        for (const dr of deviceRects) {
          const hits = dr.leds.filter((l) => l.cx >= xMin && l.cx <= xMax && l.cy >= yMin && l.cy <= yMax).map((l) => l.idx);
          if (hits.length > 0) {
            const base = st.additive && scope.kind === "leds" && scope.id === dr.id ? new Set(scope.indices) : new Set();
            hits.forEach((i) => base.add(i));
            selectedDeviceIds = new Set([dr.id]);
            scope = { kind: "leds", id: dr.id, indices: base };
            renderAll();
            break;
          }
        }
      }
    }
  }
});

// --- Header- & Modal-Events ---

let modalGameValue = "";

function openModal(titleText, placeholder = "", multiline = false, gameExe = null) {
  return new Promise(async (resolve) => {
    const gameRow = document.getElementById("modal-game-row");
    const gameInp = document.getElementById("modal-game");
    modalGameValue = "";
    gameRow.classList.toggle("hidden", gameExe === null);
    if (gameExe !== null) {
      gameInp.value = gameExe;
      try {
        const procs = await invoke("list_running_processes");
        document.getElementById("modal-game-list").innerHTML = procs
          .filter((n) => n.endsWith(".exe") || !n.includes("."))
          .map((n) => `<option value="${n.replace(/"/g, "")}"></option>`)
          .join("");
      } catch (_) {}
    }
    const modal = document.getElementById("modal");
    const inp = document.getElementById("modal-input");
    const ta = document.getElementById("modal-textarea");
    document.getElementById("modal-title").textContent = titleText;
    if (multiline) {
      inp.classList.add("hidden");
      ta.classList.remove("hidden");
      ta.value = placeholder;
      modal.classList.remove("hidden");
      ta.focus();
    } else {
      ta.classList.add("hidden");
      inp.classList.remove("hidden");
      inp.value = placeholder;
      modal.classList.remove("hidden");
      inp.focus();
    }

    const close = (val) => {
      modalGameValue = gameInp.value.trim();
      modal.classList.add("hidden");
      gameRow.classList.add("hidden");
      resolve(val);
    };
    const readVal = () => (multiline ? ta.value.trim() : inp.value.trim()) || null;
    document.getElementById("modal-cancel").onclick = () => close(null);
    document.getElementById("modal-ok").onclick = () => close(readVal());
    inp.onkeydown = (ev) => {
      if (ev.key === "Enter") close(readVal());
      if (ev.key === "Escape") close(null);
    };
  });
}

function confirmModal(title, text, yesLabel = null) {
  return new Promise((resolve) => {
    const modal = document.getElementById("confirm-modal");
    document.getElementById("confirm-title").textContent = title;
    document.getElementById("confirm-text").textContent = text;
    modal.classList.remove("hidden");
    const yes = document.getElementById("confirm-yes");
    yes.textContent = yesLabel || "Ja";
    yes.classList.toggle("btn-danger", yesLabel !== null);
    document.getElementById("confirm-no").textContent = yesLabel ? "Abbrechen" : "Nein";
    const close = (v) => {
      modal.classList.add("hidden");
      document.removeEventListener("keydown", onKey, true);
      resolve(v);
    };
    const onKey = (ev) => {
      if (ev.key === "Escape") close(false);
    };
    document.addEventListener("keydown", onKey, true);
    document.getElementById("confirm-no").onclick = () => close(false);
    yes.onclick = () => close(true);
    yes.focus();
  });
}

document.getElementById("profile-select").onchange = async (e) => {
  store = await invoke("switch_profile", { name: e.target.value });
  renderAll();
};

document.getElementById("btn-save-profile").onclick = async () => {
  const name = await openModal("Profil speichern als", store.active_profile, false, store.profiles.find((p) => p.name === store.active_profile)?.game_exe || "");
  if (name) {
    try {
      store = await invoke("save_profile_as", { name, gameExe: modalGameValue });
      renderAll();
      toast(`Profil "${name}" gespeichert`);
    } catch (err) {
      toast(String(err), "err");
    }
  }
};

// Profil-Popover Aktionen
const popover = document.getElementById("profile-popover");
document.getElementById("btn-profile-menu").onclick = (e) => {
  e.stopPropagation();
  popover.classList.toggle("hidden");
};
window.addEventListener("click", () => popover.classList.add("hidden"));

document.getElementById("act-prof-default").onclick = async () => {
  const cur = store.active_profile;
  const name = store.default_profile === cur ? "" : cur;
  try {
    store = await invoke("set_default_profile", { name });
    renderAll();
    toast(name ? `"${name}" wird beim Start geladen` : "Beim Start wird das zuletzt aktive Profil geladen");
  } catch (err) {
    toast(String(err), "err");
  }
};

document.getElementById("act-prof-dup").onclick = async () => {
  const cur = store.active_profile;
  const name = await openModal("Profil duplizieren als", `${cur} Kopie`);
  if (name) {
    try {
      store = await invoke("duplicate_profile", { sourceName: cur, newName: name });
      renderAll();
      toast(`Profil "${name}" erstellt`);
    } catch (err) {
      toast(String(err), "err");
    }
  }
};

document.getElementById("act-prof-ren").onclick = async () => {
  const cur = store.active_profile;
  const name = await openModal("Profil umbenennen", cur);
  if (name && name !== cur) {
    try {
      store = await invoke("rename_profile", { oldName: cur, newName: name });
      renderAll();
      toast(`Profil umbenannt in "${name}"`);
    } catch (err) {
      toast(String(err), "err");
    }
  }
};

document.getElementById("act-prof-exp").onclick = async () => {
  try {
    const json = await invoke("export_profile_json", { name: store.active_profile });
    await openModal(`Profil-JSON (${store.active_profile})`, json, true);
  } catch (err) {
    toast(String(err), "err");
  }
};

document.getElementById("act-prof-imp").onclick = async () => {
  const json = await openModal("Profil-JSON einfügen", "", true);
  if (json) {
    try {
      store = await invoke("import_profile_json", { json });
      renderAll();
      toast(`Profil "${store.active_profile}" importiert`);
    } catch (err) {
      toast(String(err), "err");
    }
  }
};

document.getElementById("act-prof-del").onclick = async () => {
  const cur = store.active_profile;
  if (!(await confirmModal("Profil löschen?", `„${cur}“ wird mit allen Effekten, Gruppen und der Anordnung gelöscht. Das lässt sich nicht rückgängig machen.`, "Löschen"))) return;
  try {
    store = await invoke("delete_profile", { name: cur });
    renderAll();
    toast(`Profil "${cur}" gelöscht`);
  } catch (err) {
    toast(String(err), "err");
  }
};

document.getElementById("btn-undo").onclick = doUndo;
document.getElementById("btn-redo").onclick = doRedo;

document.getElementById("btn-toggle-chassis").onclick = (e) => {
  showChassis = !showChassis;
  e.currentTarget.classList.toggle("active", showChassis);
};
document.getElementById("btn-toggle-screen").onclick = async () => {
  const currentlyVisible = isScreenVisible();
  if (currentlyVisible) {
    showScreenMode = "off";
  } else {
    showScreenMode = "on";
    if (store && !store.screen_box) {
      store = await invoke("set_screen_box", { screenBox: [0.50, 0.20, 0.42, 0.24] });
    }
  }
  document.getElementById("btn-toggle-screen").classList.toggle("active", isScreenVisible());
};
document.getElementById("btn-toggle-snap").onclick = (e) => {
  snapEnabled = !snapEnabled;
  e.currentTarget.classList.toggle("active", snapEnabled);
};
document.getElementById("btn-toggle-test").onclick = (e) => {
  hoverTestEnabled = !hoverTestEnabled;
  e.currentTarget.classList.toggle("active", hoverTestEnabled);
  toast(hoverTestEnabled ? "Hover-Test aktiv: LEDs blitzen bei Mauskontakt" : "Hover-Test deaktiviert");
};
document.getElementById("btn-zoom-reset").onclick = () => {
  cam = { zoom: 1.0, panX: 0, panY: 0 };
  document.getElementById("btn-zoom-reset").textContent = "100%";
};

// Diagnose & Log Modal
async function renderDiagnosticsModal() {
  const diag = await invoke("get_diagnostics");
  const body = document.getElementById("diag-body");
  body.innerHTML = "";

  const tbl = document.createElement("table");
  tbl.className = "diag-table";
  tbl.innerHTML = `<thead><tr><th>Treiber</th><th>Status</th><th>Latenz</th><th>Frames</th><th>Reconnects</th><th>Letzter Fehler</th></tr></thead>`;
  const tb = document.createElement("tbody");
  for (const h of diag.hardware) {
    const tr = document.createElement("tr");
    tr.innerHTML = `<td class="mono">${escHtml(h.hw_id)}</td><td style="color:var(${h.connected ? "--ok" : "--dim"})">${h.connected ? "Verbunden" : "Getrennt"}</td><td class="mono">${h.write_latency_ms.toFixed(1)} ms</td><td class="mono">${h.frames}</td><td class="mono">${h.reconnects}</td><td style="color:var(${h.last_error ? "--err" : "--dim"})">${escHtml(h.last_error || "–")}</td>`;
    tb.appendChild(tr);
  }
  tbl.appendChild(tb);
  body.appendChild(tbl);

  const pathLbl = document.createElement("div");
  pathLbl.style.fontSize = "12px";
  pathLbl.style.color = "var(--dim)";
  pathLbl.textContent = `Logdatei: ${diag.log_path}`;
  body.appendChild(pathLbl);

  const logPre = document.createElement("pre");
  logPre.className = "diag-log";
  logPre.textContent = (diag.logs || []).join("\n") || "(noch keine Einträge)";
  body.appendChild(logPre);
  logPre.scrollTop = logPre.scrollHeight;
}

document.getElementById("btn-diagnostics").onclick = async () => {
  await renderDiagnosticsModal();
  document.getElementById("diag-modal").classList.remove("hidden");
};
document.getElementById("diag-refresh").onclick = renderDiagnosticsModal;
document.getElementById("diag-open-folder").onclick = () => invoke("open_log_folder");
document.getElementById("diag-close").onclick = () => document.getElementById("diag-modal").classList.add("hidden");
document.getElementById("diag-close-x").onclick = () => document.getElementById("diag-modal").classList.add("hidden");

// Hardware-Erkennung & Test Modal
let lastDiscovery = null;
const testStatusByHw = new Map();

function renderDiscoveryBody() {
  const body = document.getElementById("disc-body");
  body.innerHTML = "";
  if (!lastDiscovery) {
    body.innerHTML = `<div class="hint-box">Suche nach angeschlossener RGB-Hardware…</div>`;
    return;
  }

  const hint = document.createElement("div");
  hint.className = "hint-box";
  hint.textContent =
    "Scannt USB-HID, SMBus (RAM) und GPU-I2C. Neu erkannte, unterstützte Geräte werden automatisch aktiviert und können direkt per R/G/B/Weiß-Sequenz getestet werden.";
  body.appendChild(hint);

  const list = document.createElement("div");
  list.className = "disc-list";

  for (const c of lastDiscovery.supported || []) {
    const card = document.createElement("div");
    card.className = "disc-card";

    const head = document.createElement("div");
    head.className = "disc-head";
    const title = document.createElement("div");
    title.className = "disc-title";
    title.innerHTML = `<span class="status-dot ${c.connected ? "online" : ""}"></span><span>${escHtml(c.label)}</span>`;

    const badges = document.createElement("div");
    badges.className = "disc-badges";
    if (c.newly_connected) {
      const b = document.createElement("span");
      b.className = "disc-badge new";
      b.textContent = "Neu aktiviert";
      badges.appendChild(b);
    } else if (c.connected) {
      const b = document.createElement("span");
      b.className = "disc-badge ok";
      b.textContent = "Aktiv";
      badges.appendChild(b);
    } else {
      const b = document.createElement("span");
      b.className = "disc-badge";
      b.textContent = "Nicht gefunden";
      badges.appendChild(b);
    }

    const tInfo = testStatusByHw.get(c.hw_id);
    if (tInfo) {
      const tb = document.createElement("span");
      tb.className = "disc-badge " + (tInfo.ok ? "ok" : "err");
      tb.textContent = tInfo.ok ? "Test OK" : "Test fehlgeschlagen";
      badges.appendChild(tb);
    }
    head.append(title, badges);
    card.appendChild(head);

    const meta = document.createElement("div");
    meta.className = "disc-meta";
    if (c.connected) {
      meta.innerHTML =
        `<span><b>${escHtml(c.product_name)}</b></span>` +
        (c.bus_info ? `<span class="mono">${escHtml(c.bus_info)}</span>` : "") +
        `<span>${c.led_count} LEDs</span>` +
        (c.protocol ? `<span>${escHtml(c.protocol)}</span>` : "");
    } else {
      meta.textContent = c.last_error ? `Info: ${c.last_error}` : "Gerät aktuell nicht angeschlossen oder nicht aktiv.";
    }
    card.appendChild(meta);

    if (tInfo && !tInfo.ok && tInfo.error) {
      const errDiv = document.createElement("div");
      errDiv.style.fontSize = "12px";
      errDiv.style.color = "var(--err)";
      errDiv.textContent = tInfo.error;
      card.appendChild(errDiv);
    }

    if (c.connected) {
      const acts = document.createElement("div");
      acts.className = "disc-actions";

      if (c.hw_id === "fans") {
        const presetWrap = document.createElement("label");
        presetWrap.className = "field-inline";
        presetWrap.style.fontSize = "12px";
        presetWrap.innerHTML = `<span>Lüfter-LEDs</span>`;
        const sel = document.createElement("select");
        for (const [cnt, lbl] of [
          [24, "24 LEDs (6× ML Pro)"],
          [48, "48 LEDs (6× SP Pro)"],
          [72, "72 LEDs (6× HD)"],
          [96, "96 LEDs (6× LL120/140)"],
          [204, "204 LEDs (6× QL120/140)"],
        ]) {
          const opt = document.createElement("option");
          opt.value = String(cnt);
          opt.textContent = lbl;
          if ((lastDiscovery.fans_leds || 48) === cnt) opt.selected = true;
          sel.appendChild(opt);
        }
        sel.onchange = async () => {
          const val = Number(sel.value);
          store = await invoke("set_fans_leds", { leds: val });
          lastDiscovery.fans_leds = val;
          devices = await invoke("get_devices");
          renderAll();
          toast(`Lüfter-Controller auf ${val} LEDs umgestellt`);
        };
        presetWrap.appendChild(sel);
        acts.appendChild(presetWrap);
      } else if (c.hw_id === "ram" && c.led_count >= 20) {
        const n = Math.round(c.led_count / 10);
        let order = (store.hardware.ram_order || []);
        if (order.length !== n || new Set(order).size !== n || order.some((i) => i < 0 || i >= n)) {
          order = Array.from({ length: n }, (_, i) => i);
        }
        const wrap = document.createElement("div");
        wrap.style.cssText = "display:flex;flex-wrap:wrap;gap:6px;align-items:center;font-size:12px";
        wrap.innerHTML = `<span>Reihenfolge (links → rechts):</span>`;
        order.forEach((mod, pos) => {
          const sel = document.createElement("select");
          sel.title = `Position ${pos + 1} von links`;
          for (let m = 0; m < n; m++) {
            const opt = document.createElement("option");
            opt.value = String(m);
            opt.textContent = `Riegel ${m + 1}`;
            if (m === mod) opt.selected = true;
            sel.appendChild(opt);
          }
          sel.onchange = async () => {
            const next = order.slice();
            const other = next.indexOf(Number(sel.value));
            next[other] = next[pos];
            next[pos] = Number(sel.value);
            store = await invoke("set_ram_order", { order: next });
            renderDiscoveryBody();
            toast("RAM-Reihenfolge gespeichert");
          };
          wrap.appendChild(sel);
        });
        acts.appendChild(wrap);
      } else {
        acts.appendChild(document.createElement("span"));
      }

      const btnTest = document.createElement("button");
      btnTest.className = "btn btn-sm";
      btnTest.textContent = "Testen (RGBW)";
      btnTest.onclick = async () => {
        btnTest.disabled = true;
        btnTest.textContent = "Teste…";
        try {
          const res = await invoke("test_hardware", { hwIds: [c.hw_id] });
          const r = res[0];
          if (r) testStatusByHw.set(c.hw_id, r);
          toast(r && r.ok ? `${c.label}: Test OK` : `${c.label}: ${r?.error || "Fehler"}`, r && r.ok ? "ok" : "err");
        } catch (err) {
          toast(String(err), "err");
        } finally {
          renderDiscoveryBody();
        }
      };
      acts.appendChild(btnTest);
      card.appendChild(acts);
    }

    list.appendChild(card);
  }
  body.appendChild(list);

  const unknown = lastDiscovery.unknown_usb || [];
  const unkTitle = document.createElement("div");
  unkTitle.className = "section-head";
  unkTitle.style.marginTop = "4px";
  unkTitle.textContent = `Weitere USB-RGB-Geräte ohne Treiber (${unknown.length})`;
  body.appendChild(unkTitle);

  if (unknown.length === 0) {
    const empty = document.createElement("div");
    empty.className = "hint-box";
    empty.textContent = "Keine weiteren bekannten USB-RGB-Geräte gefunden.";
    body.appendChild(empty);
  } else {
    const unkList = document.createElement("div");
    unkList.className = "disc-list";
    for (const u of unknown) {
      const row = document.createElement("div");
      row.className = "disc-card";
      row.innerHTML =
        `<div class="disc-head"><div class="disc-title">${escHtml(u.product)}</div><span class="disc-badge">${escHtml(u.vendor)}</span></div>` +
        `<div class="disc-meta"><span class="mono">${escHtml(u.vid)}:${escHtml(u.pid)}</span><span>Interface #${u.interface}</span>` +
        `<span>${u.via_raw_hid ? "VIA Raw-HID (ohne VialRGB)" : "Hersteller-Protokoll nicht integriert"}</span></div>`;
      unkList.appendChild(row);
    }
    body.appendChild(unkList);
  }
}

async function runHardwareScan(reset = false, purge = false) {
  const btnScan = document.getElementById("disc-rescan");
  const btnTestAll = document.getElementById("disc-test-all");
  btnScan.disabled = true;
  btnTestAll.disabled = true;
  btnScan.textContent = "Scanne…";
  try {
    lastDiscovery = await invoke(reset ? "reset_and_scan_hardware" : "scan_hardware", reset ? {} : { purge });
    if (reset) store = await invoke("get_store");
    for (const c of lastDiscovery.supported || []) {
      if (c.tested_ok !== null && c.tested_ok !== undefined) {
        testStatusByHw.set(c.hw_id, { hw_id: c.hw_id, ok: c.tested_ok, error: c.test_error });
      }
    }
    devices = await invoke("get_devices");
    renderAll();
    const newCount = (lastDiscovery.supported || []).filter((c) => c.newly_connected).length;
    if (newCount > 0) {
      toast(`${newCount} neue Hardware-Komponente(n) erkannt & aktiviert`);
    }
  } catch (err) {
    toast(String(err), "err");
  } finally {
    btnScan.disabled = false;
    btnTestAll.disabled = false;
    btnScan.textContent = "Erneut scannen";
    renderDiscoveryBody();
  }
}

async function openDiscoveryModal() {
  lastDiscovery = null;
  document.getElementById("discovery-modal").classList.remove("hidden");
  renderDiscoveryBody();
  await runHardwareScan();
}

document.getElementById("btn-scan-hardware").onclick = openDiscoveryModal;
document.getElementById("disc-rescan").onclick = () => runHardwareScan(false, true);
document.getElementById("disc-reset").onclick = async () => {
  const ok = await confirmModal("Alle Geräte entfernen?", "Alle Geräte entfernen und neu suchen? Nur erkannte RGB-Hardware wird wieder aktiviert.", "Entfernen & suchen");
  if (ok) await runHardwareScan(true);
};
document.getElementById("disc-test-all").onclick = async () => {
  if (!lastDiscovery) return;
  const ids = (lastDiscovery.supported || []).filter((c) => c.connected).map((c) => c.hw_id);
  if (ids.length === 0) return toast("Keine verbundenen Geräte zum Testen", "err");
  const btn = document.getElementById("disc-test-all");
  btn.disabled = true;
  btn.textContent = "Teste alle…";
  try {
    const res = await invoke("test_hardware", { hwIds: ids });
    for (const r of res) testStatusByHw.set(r.hw_id, r);
    const okCount = res.filter((r) => r.ok).length;
    toast(`Hardware-Test: ${okCount} / ${res.length} erfolgreich`, okCount === res.length ? "ok" : "err");
  } catch (err) {
    toast(String(err), "err");
  } finally {
    btn.disabled = false;
    btn.textContent = "Alle verbundenen testen";
    renderDiscoveryBody();
  }
};
// Schließt nur, wenn Drücken und Loslassen auf dem Hintergrund liegen; sonst schließt das Markieren von Text per Maus-Ziehen den Dialog
function onBackdropClick(id, close) {
  const el = document.getElementById(id);
  let pressedOnBackdrop = false;
  el.addEventListener("mousedown", (e) => { pressedOnBackdrop = e.target === el; });
  el.addEventListener("click", (e) => {
    if (e.target === el && pressedOnBackdrop) close();
    pressedOnBackdrop = false;
  });
}

document.getElementById("disc-close").onclick = () => document.getElementById("discovery-modal").classList.add("hidden");
document.getElementById("disc-close-x").onclick = () => document.getElementById("discovery-modal").classList.add("hidden");
onBackdropClick("discovery-modal", () => document.getElementById("discovery-modal").classList.add("hidden"));

// Globale Tastenkürzel
window.addEventListener("keydown", async (e) => {
  if (e.code === "Space" || e.key === " ") {
    if (isEditableTarget(e.target) || document.querySelector(".modal:not(.hidden)")) return;
    e.preventDefault();
    if (!spacePanActive) {
      spacePanActive = true;
      updateCanvasCursor();
    }
    return;
  }
  const tag = (e.target && e.target.tagName) || "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
  if (e.ctrlKey && e.key.toLowerCase() === "z") {
    e.preventDefault();
    doUndo();
  } else if (e.ctrlKey && e.key.toLowerCase() === "y") {
    e.preventDefault();
    doRedo();
  } else if (e.ctrlKey && e.key.toLowerCase() === "a" && (scope.kind === "device" || scope.kind === "leds")) {
    e.preventDefault();
    const dev = devices.find((d) => d.id === scope.id);
    if (dev) {
      scope = { kind: "leds", id: dev.id, indices: new Set(Array.from({ length: dev.led_count }, (_, i) => i)) };
      renderAll();
    }
  } else if (e.key === "Delete" && scope.kind === "leds") {
    pushUndoSnapshot(activeProfile());
    store = await invoke("set_led_colors", { deviceId: scope.id, indices: Array.from(scope.indices), color: null });
  } else if (e.key === "Escape") {
    document.getElementById("settings-modal").classList.add("hidden");
    document.getElementById("fan-modal").classList.add("hidden");
    document.getElementById("diag-modal").classList.add("hidden");
    document.getElementById("discovery-modal").classList.add("hidden");
  }
});

window.addEventListener("keyup", (e) => {
  if ((e.code === "Space" || e.key === " ") && spacePanActive) {
    e.preventDefault();
    spacePanActive = false;
    updateCanvasCursor();
  }
});

window.addEventListener("blur", () => {
  if (listDrag) {
    const wasActive = listDrag.active;
    listDrag = null;
    if (wasActive) clearListDragUi();
  }
  if (spacePanActive || (dragState && dragState.type === "pan")) {
    spacePanActive = false;
    if (dragState && dragState.type === "pan") dragState = null;
    updateCanvasCursor();
  }
});

document.getElementById("btn-settings").onclick = () => {
  openSettingsModal();
  invoke("get_autostart")
    .then((val) => {
      autostartEnabled = Boolean(val);
      const chk = document.getElementById("chk-autostart");
      if (chk) chk.checked = autostartEnabled;
    })
    .catch(() => {});
};

const closeFanModal = () => document.getElementById("fan-modal").classList.add("hidden");
document.getElementById("btn-fans").onclick = async () => {
  aioTelemetry = await invoke("get_aio_telemetry").catch(() => null);
  boardFans = await invoke("get_board_fans").catch(() => null);
  renderFanModal();
  document.getElementById("fan-modal").classList.remove("hidden");
};
document.getElementById("fan-close-x").onclick = closeFanModal;
onBackdropClick("fan-modal", closeFanModal);
document.getElementById("settings-close-x").onclick = closeSettingsModal;
onBackdropClick("settings-modal", closeSettingsModal);

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !document.getElementById("settings-modal").classList.contains("hidden")) {
    closeSettingsModal();
  }
});

document.getElementById("btn-global-scope").onclick = () => {
  selectedDeviceIds.clear();
  scope = { kind: "global" };
  renderAll();
};

document.getElementById("btn-hardware-scope").onclick = () => {
  selectedDeviceIds.clear();
  scope = { kind: "hardware" };
  renderAll();
};

document.getElementById("btn-add-group").onclick = async () => {
  const name = await openModal("Neue Zone / Gruppe anlegen", "Gehäuse");
  if (name) {
    store = await invoke("set_group_effect", { group: name, effect: { ...activeProfile().global } });
    selectedDeviceIds.clear();
    scope = { kind: "group", name };
    renderAll();
  }
};

document.getElementById("mode-move").onclick = () => {
  interactionMode = "move";
  document.getElementById("mode-move").classList.add("active");
  document.getElementById("mode-select").classList.remove("active");
  showHint();
};

document.getElementById("mode-select").onclick = () => {
  interactionMode = "select";
  document.getElementById("mode-select").classList.add("active");
  document.getElementById("mode-move").classList.remove("active");
  showHint();
};

document.getElementById("btn-hint").onclick = () => {
  const el = document.getElementById("viewport-hint");
  if (el.classList.contains("away")) showHint(20000);
  else el.classList.add("away");
};

// --- Splashscreen ---

// Die CSS-Intro-Animation läuft ca. 2,5 s (einmalig) und hält danach auf Logo + Wortmarke
const SPLASH_DURATION_MS = 3400;

function dismissSplash() {
  const splash = document.getElementById("splash-screen");
  if (!splash || splash.classList.contains("fade-out")) return;
  splash.classList.add("fade-out");
  splash.setAttribute("aria-hidden", "true");
  setTimeout(() => splash.remove(), 400);
}

document.getElementById("splash-screen")?.addEventListener("click", dismissSplash);
setTimeout(dismissSplash, SPLASH_DURATION_MS);

// Die Seitenleiste wird nach dem Umschalten neu aufgebaut; die Schalter-Animation wird deshalb
// auf dem neuen Element nachgespielt (mit negativem Delay, damit sie nahtlos weiterläuft).
function initSwitchAnimator() {
  const SPAN_MS = 600;
  let last = null;
  document.addEventListener("change", (e) => {
    const sw = e.target && e.target.closest ? e.target.closest(".switch[data-sw-key]") : null;
    if (sw) last = { key: sw.dataset.swKey, on: e.target.checked, t: performance.now() };
  }, true);
  const list = document.getElementById("device-list");
  if (!list) return;
  new MutationObserver(() => {
    if (!last) return;
    const elapsed = performance.now() - last.t;
    if (elapsed > SPAN_MS) { last = null; return; }
    for (const sw of list.querySelectorAll(".switch[data-sw-key]")) {
      if (sw.dataset.swKey !== last.key || sw.classList.contains("sw-play-on") || sw.classList.contains("sw-play-off")) continue;
      const input = sw.querySelector("input");
      if (!input || input.checked !== last.on) continue;
      sw.style.setProperty("--sw-d", `${-Math.round(elapsed)}ms`);
      sw.classList.add(last.on ? "sw-play-on" : "sw-play-off");
      const clear = (ev) => {
        if (!ev.animationName.startsWith("sw-thumb")) return;
        sw.removeEventListener("animationend", clear);
        sw.classList.remove("sw-play-on", "sw-play-off");
        sw.style.removeProperty("--sw-d");
      };
      sw.addEventListener("animationend", clear);
    }
  }).observe(list, { childList: true, subtree: true });
}

// --- Initialisierung & 30-FPS-Preview-Stream ---

async function init() {
  resizeCanvas();
  window.addEventListener("resize", resizeCanvas);
  new ResizeObserver(resizeCanvas).observe(wrap);
  initRangeFill();

  devices = await invoke("get_devices");
  store = await invoke("get_store");
  autostartEnabled = await invoke("get_autostart");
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
        invoke("get_devices").then((fresh) => {
          if (Array.isArray(fresh) && fresh.length > 0) devices = fresh;
          renderSidebarLeft();
          const hwNow = new Map();
          for (const d of devices) {
            if (!hwNow.has(d.hw_id)) hwNow.set(d.hw_id, d.connected);
          }
          const connCount = Array.from(hwNow.values()).filter(Boolean).length;
          document.getElementById("stat-devices").textContent = `${connCount} / ${hwNow.size} Geräte`;
        });
      }
    }
    const nowMs = performance.now();
    if (document.hidden || nowMs - lastDomTs < 100) return;
    lastDomTs = nowMs;
    const audioTxt = pkt.stealth_active
      ? "Stealth (Sperre)"
      : pkt.active_rule
      ? `Regel: ${pkt.active_rule}`
      : pkt.audio_active
      ? "Audio: Aktiv"
      : "Audio: Bereit";
    document.getElementById("stat-audio").textContent = audioTxt;
    document.getElementById("val-water").style.color = pkt.temp_warning ? "var(--err)" : "";

    // Telemetrie-Balken im Footer
    const cpuPct = Math.round(pkt.cpu * 100);
    const gpuPct = Math.round(pkt.gpu * 100);
    const ramPct = Math.round(pkt.ram * 100);
    document.getElementById("val-cpu").textContent = `${cpuPct}%`;
    document.getElementById("bar-cpu").style.width = `${cpuPct}%`;
    document.getElementById("val-gpu").textContent = `${gpuPct}%`;
    document.getElementById("bar-gpu").style.width = `${gpuPct}%`;
    document.getElementById("val-ram").textContent = `${ramPct}%`;
    document.getElementById("bar-ram").style.width = `${ramPct}%`;
    document.getElementById("val-water").textContent = pkt.liquid > 0 ? `${pkt.liquid.toFixed(1)} °C` : "–";

    // Live-Farben der Karten links
    if (Array.isArray(pkt.rgb)) {
      for (const dev of devices) {
        const base = dev.rgb_base || 0;
        let live = "";
        if (dev.connected && dev.slot_index !== null && dev.slot_index !== undefined && base + 2 < pkt.rgb.length) {
          let sr = 0, sg = 0, sb = 0, n = 0;
          const step = Math.max(1, Math.floor(dev.led_count / Math.min(dev.led_count, 8)));
          for (let li = 0; li < dev.led_count && base + li * 3 + 2 < pkt.rgb.length; li += step) {
            sr += pkt.rgb[base + li * 3];
            sg += pkt.rgb[base + li * 3 + 1];
            sb += pkt.rgb[base + li * 3 + 2];
            n++;
          }
          if (n > 0) live = liveRgb(sr / n, sg / n, sb / n);
        }
        liveColors.set(dev.id, live);
        const chip = document.querySelector(`[data-hw-dot="${CSS.escape(dev.id)}"]`);
        if (chip) applyLive(chip, dev.id);
      }
      updateFxLive();
    }

    if (pkt.room_colors) {
      for (const node of getRoomNodes()) {
        const cols = pkt.room_colors[node.previewKey];
        const rgb = node.enabled && Array.isArray(cols) && cols.length ? cols[0] : null;
        liveColors.set(node.previewKey, rgb ? liveRgb(rgb[0], rgb[1], rgb[2]) : "");
        const chip = document.querySelector(`[data-room-dot="${CSS.escape(node.previewKey)}"]`);
        if (chip) applyLive(chip, node.previewKey);
      }
    }

    // 16-Band Mini-Equalizer bei aktivem Audio
    const showEq = pkt.audio_active && Array.isArray(pkt.bands);
    eqCanvas.classList.toggle("hidden", !showEq);
    if (showEq) {
      eqCtx.clearRect(0, 0, eqCanvas.width, eqCanvas.height);
      const bw = eqCanvas.width / pkt.bands.length;
      for (let i = 0; i < pkt.bands.length; i++) {
        const h = Math.max(1.5, Math.min(1, pkt.bands[i]) * (eqCanvas.height - 2));
        eqCtx.fillStyle = `hsl(${220 - (i / pkt.bands.length) * 190}, 85%, 62%)`;
        eqCtx.fillRect(i * bw + 0.5, eqCanvas.height - h, Math.max(2, bw - 1.5), h);
      }
    }
  };
  await invoke("start_preview_stream", { channel });

  await listen("store-updated", async () => {
    store = await invoke("get_store");
    renderAll();
  });

  initSwitchAnimator();
  startBoardFanPolling();
  applyLanguage();
  setTimeout(maybeAutoCheckUpdates, 2500);
  setInterval(maybeAutoCheckUpdates, 3600 * 1000);
  if (!localStorage.getItem("lumen.onboarded")) {
    setTimeout(() => openOnboarding(0), 2100);
  }

  requestAnimationFrame(drawCanvas);
  await listen("lumen-notice", (ev) => toast(ev.payload, "err"));
  showLoadNotice();
}

async function showLoadNotice() {
  const text = await invoke("get_load_notice").catch(() => null);
  if (!text) return;
  const closed = confirmModal("Hinweis zu deinen Einstellungen", text);
  const no = document.getElementById("confirm-no");
  no.style.display = "none";
  document.getElementById("confirm-yes").textContent = "Verstanden";
  await closed;
  no.style.display = "";
}

// --- In-App Update-Check ---
function askUpdate(info) {
  return new Promise((resolve) => {
    const modal = document.getElementById("update-modal");
    document.getElementById("update-modal-text").textContent =
      `Version ${info.latest} ist verfügbar (aktuell: v${info.current}). Möchtest du jetzt aktualisieren? Das Update wird heruntergeladen und installiert, danach startet Lumen neu.`;
    modal.classList.remove("hidden");
    const close = (v) => { modal.classList.add("hidden"); resolve(v); };
    document.getElementById("update-later").onclick = () => close(false);
    document.getElementById("update-now").onclick = () => close(true);
  });
}

async function maybeAutoCheckUpdates() {
  const u = store && store.updates;
  if (!u || !u.auto_check) return;
  const due = u.last_check_unix + Math.max(1, u.interval_days) * 86400;
  if (Date.now() / 1000 < due) return;
  await checkUpdates(false);
}

async function checkUpdates(manual) {
  try {
    const info = await invoke("check_for_update");
    if (store && store.updates) {
      store = await invoke("set_update_settings", {
        updates: { ...store.updates, last_check_unix: Math.floor(Date.now() / 1000) },
      });
    }
    const badge = document.getElementById("btn-update");
    if (info && info.has_update) {
      badge.textContent = `Update ${info.latest}`;
      badge.classList.remove("hidden");
      badge.onclick = () => installUpdate(info, badge);
      if (await askUpdate(info)) installUpdate(info, badge);
    } else if (manual) {
      toast(`Du nutzt bereits die aktuelle Version v${info.current}`);
    }
  } catch (e) {
    if (manual) toast(String(e), "err");
  }
}

async function installUpdate(info, badge) {
  if (badge.dataset.busy) return;
  badge.dataset.busy = "1";
  const unlisten = await listen("update-progress", (ev) => {
    const [done, total] = ev.payload;
    badge.textContent = total ? `Lade ${Math.round((done / total) * 100)} %` : "Lade …";
  });
  try {
    badge.textContent = "Lade …";
    await invoke("install_update");
  } catch (e) {
    toast(`Automatisches Update nicht möglich: ${e}`, "err");
    badge.textContent = `Update ${info.latest}`;
    delete badge.dataset.busy;
    invoke("open_external_url", { url: info.url });
  } finally {
    unlisten();
  }
}

// --- Erststart-Onboarding-Assistent ---
const ONBOARD_STEPS = [
  {
    icon: DEV_ICONS.board,
    title: "Deine Hardware, direkt angesteuert",
    text: "Lumen erkennt Mainboard, GPU, Lüfter, AIO, RAM, Controller und Makropads automatisch. Oben links über „Erkennen“ kannst du neue Geräte jederzeit scannen und per RGBW-Test prüfen.",
  },
  {
    icon: DEV_ICONS.fans,
    title: "2D-Ansicht und Szenen",
    text: "Verschiebe deine Komponenten im 2D-Layout exakt wie in deinem PC. Sie docken an PC-Gehäuse oder Monitor an und wandern mit. Per Rechtsklick öffnest du das Geräte-Menü (u. a. „Verankern an“); rechts wählst du Szenen, Effekte und eigene Verläufe.",
  },
  {
    icon: DEV_ICONS.smarthome,
    title: "Module nach Bedarf",
    text: "Unter Einstellungen → Module aktivierst du nach Bedarf H150i-Lüfterkurven, Home Assistant / Yeelight / WLED, Nanoleaf, OpenRGB-Bridge, WASM-Plugins oder den Custom-Build-Generator.",
  },
];
let onboardIdx = 0;

function openOnboarding(idx = 0) {
  onboardIdx = idx;
  renderOnboarding();
  document.getElementById("onboard-modal").classList.remove("hidden");
}

function renderOnboarding() {
  const step = ONBOARD_STEPS[onboardIdx];
  document.getElementById("onboard-body").innerHTML =
    `<div class="onboard-step"><div class="onboard-icon">${step.icon}</div><h3>${escHtml(step.title)}</h3><p>${escHtml(step.text)}</p>${onboardIdx === 0 ? '<button id="onboard-reset" class="btn btn-ghost">Zurücksetzen &amp; neu suchen</button>' : ""}</div>`;
  const resetBtn = document.getElementById("onboard-reset");
  if (resetBtn) {
    resetBtn.onclick = async () => {
      finishOnboarding();
      document.getElementById("discovery-modal").classList.remove("hidden");
      lastDiscovery = null;
      renderDiscoveryBody();
      document.getElementById("disc-reset").click();
    };
  }
  const dots = document.getElementById("onboard-dots");
  dots.innerHTML = ONBOARD_STEPS.map((_, i) => `<span class="onboard-dot ${i === onboardIdx ? "active" : ""}"></span>`).join("");
  document.getElementById("onboard-prev").disabled = onboardIdx === 0;
  document.getElementById("onboard-next").textContent = onboardIdx === ONBOARD_STEPS.length - 1 ? "Los geht's" : "Weiter";
}

function finishOnboarding() {
  localStorage.setItem("lumen.onboarded", "1");
  document.getElementById("onboard-modal").classList.add("hidden");
}

document.getElementById("onboard-skip").onclick = finishOnboarding;
document.getElementById("onboard-prev").onclick = () => {
  if (onboardIdx > 0) { onboardIdx--; renderOnboarding(); }
};
document.getElementById("onboard-next").onclick = () => {
  if (onboardIdx < ONBOARD_STEPS.length - 1) { onboardIdx++; renderOnboarding(); }
  else finishOnboarding();
};

if (NO_SCREEN_SYNC) document.getElementById("btn-toggle-screen")?.remove();
init();
