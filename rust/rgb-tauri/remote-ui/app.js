"use strict";

const EFFECT_LABELS = {
  system: "System", static: "Statisch", gradient: "Verlauf", breathe: "Atmen", rainbow: "Regenbogen", comet: "Komet", fire: "Feuer",
  aurora: "Aurora", tetris: "Tetris (RAM)", tetris_fans: "Tetris (Lüfter)", ambilight: "Screen-Sync", reactive: "Eingabe-Puls",
  temp: "Wassertemp", cpu: "CPU-Last", gpu: "GPU-Last", ram: "RAM-Pegel", audio: "Audio Welle", audio_pulse: "Audio Bass",
  audio_vu: "Audio VU", off: "Aus",
};
const NEEDS_COLOR = new Set(["static", "gradient", "breathe", "comet", "reactive", "audio_pulse"]);
const NEEDS_SPEED = new Set(["gradient", "breathe", "rainbow", "comet", "fire", "aurora", "tetris", "tetris_fans", "reactive"]);
const KIND_LABELS = { ha: "Home Assistant", yeelight: "Yeelight", wled: "WLED", nanoleaf: "Nanoleaf" };
const TOKEN_KEY = "lumen-remote-token";

const $ = (id) => document.getElementById(id);
let token = null;
let state = null;
let pollTimer = null;
let busyUntil = 0;

function hashParams() {
  return new URLSearchParams(location.hash.replace(/^#/, ""));
}

// Das Token bleibt im URL-Hash, damit "Zum Home-Bildschirm" (iOS: eigener Speicher) es mitnehmen kann; der Hash wird nie an den Server gesendet.
function loadToken() {
  const fromHash = hashParams().get("t");
  if (fromHash) {
    localStorage.setItem(TOKEN_KEY, fromHash);
    return fromHash;
  }
  return localStorage.getItem(TOKEN_KEY);
}

async function api(path, body) {
  const res = await fetch(path, {
    method: body === undefined ? "GET" : "POST",
    headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (res.status === 401) {
    forget();
    throw new Error("unauthorized");
  }
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || res.statusText);
  return data;
}

function forget() {
  localStorage.removeItem(TOKEN_KEY);
  token = null;
  clearInterval(pollTimer);
  $("app").hidden = true;
  $("unpaired").hidden = false;
  $("unpaired-msg").textContent = "Die Kopplung ist nicht mehr gültig. Bitte am PC einen neuen QR-Code erzeugen und scannen.";
}

async function pair(code) {
  const name = /iPhone|iPad/.test(navigator.userAgent) ? "iPhone" : /Android/.test(navigator.userAgent) ? "Android" : "Smartphone";
  const res = await fetch("/api/pair", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ code, name }),
  });
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || "Kopplung fehlgeschlagen");
  localStorage.setItem(TOKEN_KEY, data.token);
  location.hash = `t=${data.token}`;
  return data.token;
}

function chip(label, active, onclick) {
  const b = document.createElement("button");
  b.className = "chip" + (active ? " active" : "");
  b.textContent = label;
  b.onclick = onclick;
  return b;
}

// Eingaben des Nutzers nicht durch Polling überschreiben, solange gezogen wird
function setIfIdle(input, value) {
  if (document.activeElement !== input && Date.now() > busyUntil) input.value = value;
}

function render() {
  const g = state.global;
  $("profiles").replaceChildren(
    ...state.profiles.map((p) => chip(p, p === state.active_profile, () => act(() => api("/api/profile", { name: p }))))
  );
  $("effects").replaceChildren(
    ...state.effects.map((e) => chip(EFFECT_LABELS[e] || e, e === g.effect, () => act(() => api("/api/effect", { effect: e }))))
  );
  $("row-color").hidden = !NEEDS_COLOR.has(g.effect);
  $("row-speed").hidden = !NEEDS_SPEED.has(g.effect);
  setIfIdle($("color"), `#${g.color}`);
  setIfIdle($("brightness"), g.brightness);
  setIfIdle($("speed"), g.speed);
  $("brightness-out").textContent = `${Math.round(($("brightness").value / 255) * 100)} %`;
  $("speed-out").textContent = `${Number($("speed").value).toFixed(2)}×`;

  $("devices-section").hidden = state.devices.length === 0;
  $("devices").replaceChildren(
    ...state.devices.map((d) => {
      const row = document.createElement("div");
      row.className = "device";
      const label = document.createElement("div");
      label.textContent = d.name;
      const sub = document.createElement("small");
      sub.textContent = KIND_LABELS[d.kind] || d.kind;
      label.appendChild(sub);
      const sw = document.createElement("label");
      sw.className = "switch";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = d.enabled;
      input.onchange = () => act(() => api("/api/device", { kind: d.kind, id: d.id, enabled: input.checked }));
      sw.append(input, document.createElement("span"));
      row.append(label, sw);
      return row;
    })
  );

  const t = state.telemetry;
  const items = [
    ["CPU", `${Math.round(t.cpu)} %`],
    ...(t.gpu == null ? [] : [["GPU", `${Math.round(t.gpu)} %`]]),
    ["RAM", `${Math.round(t.ram)} %`],
    ["Geräte", `${t.connected_count}/${t.total_count}`],
  ];
  if (t.liquid_temp_c > 0) items.push(["Wassertemp", `${t.liquid_temp_c.toFixed(1)} °C`]);
  if (t.stealth_active) items.push(["Modus", "Stealth"]);
  $("telemetry").replaceChildren(
    ...items.map(([k, v]) => {
      const d = document.createElement("div");
      const s = document.createElement("small");
      s.textContent = k;
      d.append(s, v);
      return d;
    })
  );
}

async function act(fn) {
  try {
    state = await fn();
    $("conn").classList.add("ok");
    render();
  } catch (e) {
    if (e.message !== "unauthorized") $("conn").classList.remove("ok");
  }
}

async function refresh() {
  if (Date.now() < busyUntil) return;
  await act(() => api("/api/state"));
}

function debounced(fn, ms) {
  let t;
  return (...a) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
}

function bindControls() {
  const send = debounced((payload) => act(() => api("/api/effect", payload)), 120);
  const hold = () => (busyUntil = Date.now() + 1500);
  $("color").oninput = (e) => { hold(); send({ color: e.target.value.slice(1) }); };
  $("brightness").oninput = (e) => {
    hold();
    $("brightness-out").textContent = `${Math.round((e.target.value / 255) * 100)} %`;
    send({ brightness: Number(e.target.value) });
  };
  $("speed").oninput = (e) => {
    hold();
    $("speed-out").textContent = `${Number(e.target.value).toFixed(2)}×`;
    send({ speed: Number(e.target.value) });
  };
}

async function start() {
  const code = hashParams().get("pair");
  token = loadToken();
  if (code) {
    try {
      token = await pair(code);
    } catch (e) {
      $("unpaired").hidden = false;
      $("unpaired-msg").textContent = `${e.message}. Bitte am PC einen neuen QR-Code erzeugen.`;
      return;
    }
  }
  if (!token) {
    $("unpaired").hidden = false;
    return;
  }
  $("unpaired").hidden = true;
  $("app").hidden = false;
  bindControls();
  await refresh();
  pollTimer = setInterval(refresh, 3000);
}

start();
