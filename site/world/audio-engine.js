/*
 * Webizen Open-World — Strictly Opt-In Spatial Soundscape & Time-of-Day Controller (`OW-09`)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 * - 100% muted until explicit user gesture or `webizen:audio-toggle` `{ enabled: true }`.
 * - Never creates or resumes `AudioContext` before opt-in (zero browser autoplay warnings).
 */

export const TIME_OF_DAY_PRESETS = Object.freeze([
  "dawn",
  "morning",
  "midday",
  "golden",
  "dusk",
  "night",
]);

const TIME_OF_DAY_SPECS = Object.freeze({
  dawn: Object.freeze({
    preset: "dawn",
    label: "Dawn",
    hour: 6.0,
    sun_elevation_deg: 8.0,
    sun_azimuth_deg: 74.0,
    sky_tint: [0.68, 0.56, 0.58, 1.0],
    exposure_ev: -0.05,
    ambient_c: 8.4,
    auto_headlights: false,
    auto_camp_lanterns: false,
  }),
  morning: Object.freeze({
    preset: "morning",
    label: "Morning",
    hour: 9.25,
    sun_elevation_deg: 32.0,
    sun_azimuth_deg: 56.0,
    sky_tint: [0.46, 0.67, 0.88, 1.0],
    exposure_ev: 0.15,
    ambient_c: 15.2,
    auto_headlights: false,
    auto_camp_lanterns: false,
  }),
  midday: Object.freeze({
    preset: "midday",
    label: "Midday",
    hour: 13.0,
    sun_elevation_deg: 64.0,
    sun_azimuth_deg: 355.0,
    sky_tint: [0.36, 0.58, 0.86, 1.0],
    exposure_ev: 0.05,
    ambient_c: 23.4,
    auto_headlights: false,
    auto_camp_lanterns: false,
  }),
  golden: Object.freeze({
    preset: "golden",
    label: "Golden Hour",
    hour: 17.5,
    sun_elevation_deg: 14.0,
    sun_azimuth_deg: 290.0,
    sky_tint: [0.9, 0.58, 0.34, 1.0],
    exposure_ev: 0.12,
    ambient_c: 20.6,
    auto_headlights: false,
    auto_camp_lanterns: false,
  }),
  dusk: Object.freeze({
    preset: "dusk",
    label: "Dusk",
    hour: 19.25,
    sun_elevation_deg: 2.5,
    sun_azimuth_deg: 274.0,
    sky_tint: [0.16, 0.2, 0.34, 1.0],
    exposure_ev: -0.18,
    ambient_c: 14.4,
    auto_headlights: true,
    auto_camp_lanterns: true,
  }),
  night: Object.freeze({
    preset: "night",
    label: "Night",
    hour: 22.0,
    sun_elevation_deg: -18.0,
    sun_azimuth_deg: 235.0,
    sky_tint: [0.03, 0.06, 0.14, 1.0],
    exposure_ev: -0.45,
    ambient_c: 9.2,
    auto_headlights: true,
    auto_camp_lanterns: true,
  }),
});

const SURFACE_PROFILES = Object.freeze({
  bitumen: { freq: 340, q: 0.9, gainScale: 0.055 },
  gravel: { freq: 940, q: 1.45, gainScale: 0.125 },
  grass: { freq: 620, q: 1.1, gainScale: 0.075 },
  silt: { freq: 470, q: 1.2, gainScale: 0.085 },
  creek_bank: { freq: 520, q: 1.25, gainScale: 0.09 },
});

let activeAudioHandle = null;

export function normalizeTimePreset(raw) {
  if (typeof raw !== "string") return "morning";
  const key = raw.trim().toLowerCase().replace(/[\s_]+/g, "-");
  if (key === "dawn") return "dawn";
  if (key === "morning") return "morning";
  if (key === "midday" || key === "day" || key === "noon") return "midday";
  if (key === "golden" || key === "golden-hour" || key === "afternoon") return "golden";
  if (key === "dusk" || key === "twilight" || key === "evening") return "dusk";
  if (key === "night") return "night";
  return "morning";
}

export function getTimeOfDaySpec(preset) {
  return TIME_OF_DAY_SPECS[normalizeTimePreset(preset)] || TIME_OF_DAY_SPECS.morning;
}

export function cycleTimeOfDayPreset(current) {
  const norm = normalizeTimePreset(current);
  const idx = TIME_OF_DAY_PRESETS.indexOf(norm);
  return TIME_OF_DAY_PRESETS[(idx + 1) % TIME_OF_DAY_PRESETS.length];
}

function normalizeSurface(surface) {
  if (typeof surface !== "string") return "bitumen";
  const s = surface.trim().toLowerCase().replace(/\s+/g, "_");
  if (s === "creek" || s === "creek_bank" || s === "creekbank") return "creek_bank";
  if (s in SURFACE_PROFILES) return s;
  if (s.includes("gravel")) return "gravel";
  if (s.includes("grass")) return "grass";
  if (s.includes("silt") || s.includes("sand") || s.includes("mud")) return "silt";
  return "bitumen";
}

function clamp(v, lo, hi) {
  return Math.min(hi, Math.max(lo, v));
}

function isEditableFocused(target) {
  const el =
    target && typeof target.closest === "function"
      ? target
      : typeof document !== "undefined"
        ? document.activeElement
        : null;
  if (!el || typeof el !== "object") return false;
  if (el.isContentEditable) return true;
  const tag = typeof el.tagName === "string" ? el.tagName.toUpperCase() : "";
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
}

function isAnyModalOpen() {
  if (typeof document === "undefined") return false;
  if (document.querySelector("dialog[open]")) return true;
  const modals = document.querySelectorAll('[aria-modal="true"]');
  for (const m of modals) {
    if (!m.hasAttribute("hidden") && m.style.display !== "none") {
      return true;
    }
  }
  const knownIds = [
    "webizen-world-map-modal",
    "webizen-journal-modal",
    "webizen-pack-modal",
    "webizen-civics-modal",
  ];
  for (const id of knownIds) {
    const node = document.getElementById(id);
    if (node && !node.hasAttribute("hidden") && node.style.display !== "none") {
      return true;
    }
  }
  return false;
}

function readVehicleTelemetry() {
  if (typeof window === "undefined") {
    return {
      speed_kmh: 0,
      surface: "bitumen",
      camp_deployed: false,
      driving: false,
      headlights: false,
      nearest_wildlife_m: Infinity,
    };
  }
  const v = window.__webizenVehicleState;
  if (!v || typeof v !== "object") {
    return {
      speed_kmh: 0,
      surface: "bitumen",
      camp_deployed: false,
      driving: false,
      headlights: false,
      nearest_wildlife_m: Infinity,
    };
  }
  return {
    speed_kmh: Number.isFinite(v.speed_kmh) ? Math.abs(v.speed_kmh) : 0,
    surface: normalizeSurface(v.surface),
    camp_deployed: Boolean(v.camp_deployed),
    driving: typeof v.driving === "boolean" ? v.driving : Boolean(v.active),
    headlights: Boolean(v.headlights),
    nearest_wildlife_m: Number.isFinite(v.nearest_wildlife_m)
      ? v.nearest_wildlife_m
      : Infinity,
  };
}

function ensureStyles() {
  if (typeof document === "undefined") return;
  if (document.getElementById("webizen-audio-pill-style")) return;
  const style = document.createElement("style");
  style.id = "webizen-audio-pill-style";
  style.textContent = `
#webizen-audio-pill-wrap {
  position: fixed;
  z-index: 16;
  top: max(84px, env(safe-area-inset-top));
  right: max(16px, env(safe-area-inset-right));
  display: inline-flex;
  align-items: center;
  gap: 6px;
  pointer-events: auto;
}
#webizen-audio-pill-wrap.has-native-play-toggle {
  right: max(172px, calc(4% + 148px));
}
html.clean-view #webizen-audio-pill-wrap,
#webizen-audio-pill-wrap[data-modal-open="true"] {
  display: none !important;
}
#webizen-audio-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-width: 44px;
  min-height: 40px;
  padding: 6px 13px;
  border-radius: 999px;
  border: 1px solid rgba(213, 216, 181, 0.34);
  background: rgba(11, 32, 27, 0.88);
  color: #f5eedb;
  font: 600 12px/1.15 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  letter-spacing: 0.02em;
  box-shadow: 0 10px 28px rgba(3, 14, 11, 0.48);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  cursor: pointer;
  user-select: none;
  -webkit-user-select: none;
  touch-action: manipulation;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}
#webizen-audio-pill:hover {
  border-color: rgba(239, 204, 142, 0.62);
  color: #ffd484;
}
#webizen-audio-pill[aria-pressed="true"] {
  background: rgba(28, 74, 63, 0.92);
  border-color: rgba(156, 230, 203, 0.68);
  color: #9ce6cb;
}
#webizen-audio-pill:focus-visible {
  outline: 2.5px solid #ffd484;
  outline-offset: 2px;
}
.waudio-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: rgba(194, 207, 185, 0.55);
  flex-shrink: 0;
}
#webizen-audio-pill[aria-pressed="true"] .waudio-dot {
  background: #9ce6cb;
  box-shadow: 0 0 8px rgba(156, 230, 203, 0.72);
}
.waudio-time {
  color: #efcc8e;
  font-size: 11px;
  opacity: 0.92;
}
@media (max-width: 650px) {
  #webizen-audio-pill-wrap {
    top: max(64px, env(safe-area-inset-top));
    right: max(12px, env(safe-area-inset-right));
  }
  #webizen-audio-pill-wrap.has-native-play-toggle {
    right: max(154px, calc(4% + 132px));
  }
  #webizen-audio-pill {
    min-height: 44px;
    padding: 6px 11px;
    font-size: 11px;
  }
  .waudio-time {
    display: none;
  }
}
@media (prefers-reduced-motion: reduce) {
  #webizen-audio-pill {
    transition: none !important;
  }
}
`;
  document.head.appendChild(style);
}

function createPinkNoiseBuffer(ctx, durationSec = 3.0) {
  const sampleRate = ctx.sampleRate || 44100;
  const length = Math.max(1, Math.floor(sampleRate * durationSec));
  const buffer = ctx.createBuffer(1, length, sampleRate);
  const data = buffer.getChannelData(0);

  let b0 = 0;
  let b1 = 0;
  let b2 = 0;
  let b3 = 0;
  let b4 = 0;
  let b5 = 0;
  let b6 = 0;

  for (let i = 0; i < length; i += 1) {
    const white = Math.random() * 2 - 1;
    b0 = 0.99886 * b0 + white * 0.0555179;
    b1 = 0.99332 * b1 + white * 0.0750759;
    b2 = 0.969 * b2 + white * 0.153852;
    b3 = 0.8665 * b3 + white * 0.3104856;
    b4 = 0.55 * b4 + white * 0.5329522;
    b5 = -0.7616 * b5 - white * 0.016898;
    const pink = b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362;
    b6 = white * 0.115926;
    data[i] = clamp(pink * 0.11, -0.95, 0.95);
  }
  return buffer;
}

export function initOpenWorldAudio(options = {}) {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return null;
  }
  if (activeAudioHandle) {
    return activeAudioHandle;
  }

  ensureStyles();

  let destroyed = false;
  let audioEnabled = false;
  let masterVolume = clamp(
    Number.isFinite(options.volume) ? options.volume : 0.44,
    0.05,
    1.0
  );
  let timePreset = normalizeTimePreset(options.initialTimePreset || "morning");
  let autoSuggestedHeadlights = false;
  let suppressingAudioToggleEcho = false;

  // WebAudio graph nodes — ONLY allocated on explicit user gesture / opt-in toggle
  let ctx = null;
  let masterGain = null;
  let engineOscA = null;
  let engineOscB = null;
  let engineFilter = null;
  let engineGain = null;
  let tyreSource = null;
  let tyreFilter = null;
  let tyreGain = null;
  let windSource = null;
  let windFilter = null;
  let windGain = null;
  let hornGain = null;
  let hornOscA = null;
  let hornOscB = null;
  let hornActive = false;
  let hornSafetyTimer = 0;

  let rafId = 0;
  let lastFrameMs = 0;
  let birdTimerId = 0;
  let lastProximityBirdMs = 0;
  let lastWildlifeHint = Infinity;

  // Mount accessible non-overlapping Mute/Sound pill
  let wrap = document.getElementById("webizen-audio-pill-wrap");
  const ownedWrap = !wrap;
  if (!wrap) {
    wrap = document.createElement("div");
    wrap.id = "webizen-audio-pill-wrap";
    document.body.appendChild(wrap);
  }

  let pill = document.getElementById("webizen-audio-pill");
  if (!pill) {
    pill = document.createElement("button");
    pill.id = "webizen-audio-pill";
    pill.type = "button";
    wrap.appendChild(pill);
  }

  pill.innerHTML = `
    <span class="waudio-dot" aria-hidden="true"></span>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"></polygon>
      <path class="waudio-waves" d="M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14"></path>
    </svg>
    <span class="waudio-label">Sound Off</span>
    <span class="waudio-time" aria-hidden="true">· Morning</span>
  `;

  const labelEl = pill.querySelector(".waudio-label");
  const timeEl = pill.querySelector(".waudio-time");
  const wavesEl = pill.querySelector(".waudio-waves");

  function publishTimeOfDaySnapshot() {
    const spec = getTimeOfDaySpec(timePreset);
    window.__webizenTimeOfDayState = { ...spec };
  }

  function syncUi() {
    const spec = getTimeOfDaySpec(timePreset);
    pill.setAttribute("aria-pressed", audioEnabled ? "true" : "false");
    pill.setAttribute(
      "aria-label",
      audioEnabled
        ? `Mute spatial open-world soundscape (${spec.label})`
        : `Enable spatial open-world soundscape (${spec.label})`
    );
    if (labelEl) labelEl.textContent = audioEnabled ? "Sound On" : "Sound Off";
    if (timeEl) timeEl.textContent = `· ${spec.label}`;
    if (wavesEl) wavesEl.style.opacity = audioEnabled ? "1" : "0.28";

    const hasNativePlay = Boolean(document.getElementById("native-play-toggle"));
    wrap.classList.toggle("has-native-play-toggle", hasNativePlay);
    wrap.setAttribute("data-modal-open", isAnyModalOpen() ? "true" : "false");
  }

  function ensureAudioGraph() {
    if (ctx) return true;
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (typeof AudioCtx !== "function") {
      return false;
    }

    try {
      ctx = new AudioCtx();
    } catch {
      ctx = null;
      return false;
    }

    const now = ctx.currentTime;
    const compressor = ctx.createDynamicsCompressor();
    compressor.threshold.setValueAtTime(-16, now);
    compressor.knee.setValueAtTime(14, now);
    compressor.ratio.setValueAtTime(3, now);
    compressor.attack.setValueAtTime(0.015, now);
    compressor.release.setValueAtTime(0.18, now);

    masterGain = ctx.createGain();
    masterGain.gain.setValueAtTime(0.0, now);
    masterGain.connect(compressor);
    compressor.connect(ctx.destination);

    // 1. Gentle Engine Hum (warm lowpass triangle + sine sub)
    engineFilter = ctx.createBiquadFilter();
    engineFilter.type = "lowpass";
    engineFilter.frequency.setValueAtTime(165, now);
    engineFilter.Q.setValueAtTime(0.9, now);

    engineGain = ctx.createGain();
    engineGain.gain.setValueAtTime(0.0, now);

    engineOscA = ctx.createOscillator();
    engineOscA.type = "triangle";
    engineOscA.frequency.setValueAtTime(42, now);

    engineOscB = ctx.createOscillator();
    engineOscB.type = "sine";
    engineOscB.frequency.setValueAtTime(84.4, now);

    engineOscA.connect(engineFilter);
    engineOscB.connect(engineFilter);
    engineFilter.connect(engineGain);
    engineGain.connect(masterGain);

    engineOscA.start(now);
    engineOscB.start(now);

    const pinkNoise = createPinkNoiseBuffer(ctx, 3.0);

    // 2. Tyre / Surface Rolling Texture
    tyreSource = ctx.createBufferSource();
    tyreSource.buffer = pinkNoise;
    tyreSource.loop = true;

    tyreFilter = ctx.createBiquadFilter();
    tyreFilter.type = "bandpass";
    tyreFilter.frequency.setValueAtTime(340, now);
    tyreFilter.Q.setValueAtTime(0.9, now);

    tyreGain = ctx.createGain();
    tyreGain.gain.setValueAtTime(0.0, now);

    tyreSource.connect(tyreFilter);
    tyreFilter.connect(tyreGain);
    tyreGain.connect(masterGain);
    tyreSource.start(now);

    // 3. Wind Ambience
    windSource = ctx.createBufferSource();
    windSource.buffer = pinkNoise;
    windSource.loop = true;

    windFilter = ctx.createBiquadFilter();
    windFilter.type = "lowpass";
    windFilter.frequency.setValueAtTime(420, now);
    windFilter.Q.setValueAtTime(0.6, now);

    windGain = ctx.createGain();
    windGain.gain.setValueAtTime(0.0, now);

    windSource.connect(windFilter);
    windFilter.connect(windGain);
    windGain.connect(masterGain);
    windSource.start(now, 0.7);

    // 4. Polite Dual-Tone Horn (F4 + A4 softly filtered)
    const hornFilter = ctx.createBiquadFilter();
    hornFilter.type = "lowpass";
    hornFilter.frequency.setValueAtTime(1180, now);

    hornGain = ctx.createGain();
    hornGain.gain.setValueAtTime(0.0, now);

    hornOscA = ctx.createOscillator();
    hornOscA.type = "triangle";
    hornOscA.frequency.setValueAtTime(349.23, now);

    hornOscB = ctx.createOscillator();
    hornOscB.type = "sine";
    hornOscB.frequency.setValueAtTime(440.0, now);

    hornOscA.connect(hornFilter);
    hornOscB.connect(hornFilter);
    hornFilter.connect(hornGain);
    hornGain.connect(masterGain);

    hornOscA.start(now);
    hornOscB.start(now);

    return true;
  }

  function triggerBirdOrNightCall(panHint = null, intensity = 1.0) {
    if (!audioEnabled || !ctx || !masterGain || ctx.state !== "running") return;

    const veh = readVehicleTelemetry();
    // Respectfully quiet fauna calls when driving fast or while wildlife yields
    const speedAtten = veh.driving ? clamp(1.0 - veh.speed_kmh / 45.0, 0.15, 1.0) : 1.0;
    const yieldCount = Number(window.__webizenWildlifeState?.yielding_count || 0);
    const yieldAtten = yieldCount > 0 ? 0.45 : 1.0;
    const callVol = clamp(0.08 * intensity * speedAtten * yieldAtten, 0.008, 0.11);

    const now = ctx.currentTime;
    const pan =
      typeof panHint === "number" && Number.isFinite(panHint)
        ? clamp(panHint, -0.85, 0.85)
        : (Math.random() * 2 - 1) * 0.72;

    const panner = typeof ctx.createStereoPanner === "function" ? ctx.createStereoPanner() : null;
    if (panner) {
      panner.pan.setValueAtTime(pan, now);
      panner.connect(masterGain);
    }
    const dest = panner || masterGain;

    if (timePreset === "dusk" || timePreset === "night") {
      // Gentle nocturnal bush frog / cricket pulse
      const pulseCount = 2 + Math.floor(Math.random() * 2);
      const baseHz = 560 + Math.random() * 240;
      for (let i = 0; i < pulseCount; i += 1) {
        const t0 = now + i * 0.16;
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(baseHz, t0);
        osc.frequency.exponentialRampToValueAtTime(baseHz * 0.88, t0 + 0.09);
        g.gain.setValueAtTime(0.0001, t0);
        g.gain.linearRampToValueAtTime(callVol * 0.55, t0 + 0.015);
        g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.11);
        osc.connect(g);
        g.connect(dest);
        osc.start(t0);
        osc.stop(t0 + 0.12);
      }
      return;
    }

    // Daytime Australian woodland bird motifs:
    // 0 = Superb Fairy-Wren sweet cascading trill, 1 = Crimson Rosella 2-note bell, 2 = Magpie flute
    const motif = Math.floor(Math.random() * 3);
    if (motif === 0) {
      const notes = [2850, 3180, 2960, 3420, 3100];
      notes.forEach((hz, idx) => {
        const t0 = now + idx * 0.072;
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(hz, t0);
        osc.frequency.exponentialRampToValueAtTime(hz * 1.07, t0 + 0.055);
        g.gain.setValueAtTime(0.0001, t0);
        g.gain.linearRampToValueAtTime(callVol * 0.65, t0 + 0.012);
        g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.068);
        osc.connect(g);
        g.connect(dest);
        osc.start(t0);
        osc.stop(t0 + 0.075);
      });
    } else if (motif === 1) {
      const notes = [1480, 1860];
      notes.forEach((hz, idx) => {
        const t0 = now + idx * 0.18;
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "triangle";
        osc.frequency.setValueAtTime(hz, t0);
        osc.frequency.exponentialRampToValueAtTime(hz * 0.96, t0 + 0.14);
        g.gain.setValueAtTime(0.0001, t0);
        g.gain.linearRampToValueAtTime(callVol * 0.72, t0 + 0.018);
        g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.16);
        osc.connect(g);
        g.connect(dest);
        osc.start(t0);
        osc.stop(t0 + 0.17);
      });
    } else {
      const notes = [680, 910, 790, 1020];
      notes.forEach((hz, idx) => {
        const t0 = now + idx * 0.15;
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(hz, t0);
        osc.frequency.linearRampToValueAtTime(hz * 1.04, t0 + 0.11);
        g.gain.setValueAtTime(0.0001, t0);
        g.gain.linearRampToValueAtTime(callVol * 0.85, t0 + 0.025);
        g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.14);
        osc.connect(g);
        g.connect(dest);
        osc.start(t0);
        osc.stop(t0 + 0.15);
      });
    }
  }

  function scheduleNextBirdCall() {
    window.clearTimeout(birdTimerId);
    if (!audioEnabled || destroyed) return;
    const baseDelayMs =
      timePreset === "dawn" || timePreset === "morning"
        ? 4200
        : timePreset === "golden"
          ? 5600
          : 7400;
    const jitterMs = Math.random() * 4800;
    birdTimerId = window.setTimeout(() => {
      if (!audioEnabled || destroyed) return;
      triggerBirdOrNightCall();
      scheduleNextBirdCall();
    }, baseDelayMs + jitterMs);
  }

  function setHornState(active) {
    const next = Boolean(active);
    window.clearTimeout(hornSafetyTimer);
    if (!audioEnabled || !ctx || !hornGain) {
      hornActive = false;
      return;
    }
    const now = ctx.currentTime;
    hornActive = next;
    hornGain.gain.cancelScheduledValues(now);
    hornGain.gain.setTargetAtTime(next ? 0.15 : 0.0, now, next ? 0.018 : 0.045);

    if (next) {
      // Safety auto-release in case keyup / false event was missed
      hornSafetyTimer = window.setTimeout(() => {
        if (hornActive) setHornState(false);
      }, 1800);
    }
  }

  function applyAudioEnabled(nextEnabled, { emitEvent = false, volume = null } = {}) {
    if (Number.isFinite(volume)) {
      masterVolume = clamp(volume, 0.05, 1.0);
    }

    if (nextEnabled) {
      if (!ensureAudioGraph()) {
        audioEnabled = false;
        syncUi();
        return false;
      }
      audioEnabled = true;
      if (ctx.state === "suspended") {
        ctx.resume().catch(() => {});
      }
      const now = ctx.currentTime;
      masterGain.gain.cancelScheduledValues(now);
      masterGain.gain.setTargetAtTime(masterVolume, now, 0.08);
      scheduleNextBirdCall();
      startLoop();
    } else {
      audioEnabled = false;
      window.clearTimeout(birdTimerId);
      setHornState(false);
      if (ctx && masterGain) {
        const now = ctx.currentTime;
        masterGain.gain.cancelScheduledValues(now);
        masterGain.gain.setTargetAtTime(0.0, now, 0.06);
      }
      stopLoop();
    }

    syncUi();

    if (emitEvent) {
      suppressingAudioToggleEcho = true;
      try {
        window.dispatchEvent(
          new CustomEvent("webizen:audio-toggle", {
            detail: {
              enabled: audioEnabled,
              muted: !audioEnabled,
              volume: masterVolume,
              source: "audio-pill",
            },
          })
        );
      } finally {
        suppressingAudioToggleEcho = false;
      }
    }
    return audioEnabled;
  }

  function updateSynthesisFromTelemetry(nowMs) {
    if (!audioEnabled || !ctx || !masterGain || ctx.state !== "running") return;
    const veh = readVehicleTelemetry();
    const now = ctx.currentTime;

    // 1. Engine hum: warm idle + gentle RPM pitch progression while driving
    if (veh.driving) {
      const baseHz = 36 + clamp(veh.speed_kmh, 0, 120) * 0.92;
      engineOscA.frequency.setTargetAtTime(baseHz, now, 0.09);
      engineOscB.frequency.setTargetAtTime(baseHz * 2.008, now, 0.09);
      engineFilter.frequency.setTargetAtTime(
        135 + clamp(veh.speed_kmh, 0, 120) * 2.4,
        now,
        0.1
      );
      const targetEngineGain = 0.045 + clamp(veh.speed_kmh / 95, 0, 1) * 0.06;
      engineGain.gain.setTargetAtTime(targetEngineGain, now, 0.12);
    } else {
      engineGain.gain.setTargetAtTime(0.0, now, 0.12);
    }

    // 2. Tyre rolling texture scaled by speed and road surface
    const profile = SURFACE_PROFILES[veh.surface] || SURFACE_PROFILES.bitumen;
    const rollingFactor =
      veh.driving && veh.speed_kmh > 0.6
        ? clamp((veh.speed_kmh - 0.6) / 65.0, 0, 1)
        : 0.0;
    tyreFilter.frequency.setTargetAtTime(
      profile.freq + rollingFactor * 260,
      now,
      0.1
    );
    tyreFilter.Q.setTargetAtTime(profile.q, now, 0.1);
    tyreGain.gain.setTargetAtTime(rollingFactor * profile.gainScale, now, 0.1);

    // 3. Wind ambience: natural valley breeze when walking/camped, soft airflow at speed
    const openAirBase = veh.camp_deployed || !veh.driving ? 0.042 : 0.022;
    const aeroWind = veh.driving ? clamp(veh.speed_kmh / 100, 0, 1) * 0.055 : 0.0;
    windFilter.frequency.setTargetAtTime(
      340 + (veh.driving ? veh.speed_kmh * 5.2 : 120),
      now,
      0.18
    );
    windGain.gain.setTargetAtTime(openAirBase + aeroWind, now, 0.2);

    // 4. Proximity birdsong hook when approaching calm wildlife on foot / camp
    if (
      Number.isFinite(veh.nearest_wildlife_m) &&
      veh.nearest_wildlife_m < 26 &&
      lastWildlifeHint >= 26 &&
      nowMs - lastProximityBirdMs > 6500
    ) {
      lastProximityBirdMs = nowMs;
      triggerBirdOrNightCall(null, 0.9);
    }
    lastWildlifeHint = veh.nearest_wildlife_m;
  }

  function frame(nowMs) {
    if (destroyed) return;
    rafId = window.requestAnimationFrame(frame);
    if (nowMs - lastFrameMs < 55) return;
    lastFrameMs = nowMs;
    updateSynthesisFromTelemetry(nowMs);
  }

  function startLoop() {
    if (!rafId) {
      rafId = window.requestAnimationFrame(frame);
    }
  }

  function stopLoop() {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
  }

  function applyTimePreset(nextPreset, { emit = true, suggestLights = true } = {}) {
    const norm = normalizeTimePreset(nextPreset);
    timePreset = norm;
    const spec = getTimeOfDaySpec(norm);
    publishTimeOfDaySnapshot();
    syncUi();

    if (emit) {
      window.dispatchEvent(
        new CustomEvent("webizen:time-of-day", {
          detail: {
            ...spec,
            source: "audio-engine-t",
          },
        })
      );
    }

    if (suggestLights) {
      const veh = readVehicleTelemetry();
      if (spec.auto_headlights && !veh.headlights) {
        autoSuggestedHeadlights = true;
        window.dispatchEvent(
          new CustomEvent("webizen:headlights-toggle", {
            detail: {
              source: "time-of-day-auto",
              suggested: true,
              active: true,
              preset: spec.preset,
            },
          })
        );
      } else if (!spec.auto_headlights && autoSuggestedHeadlights && veh.headlights) {
        autoSuggestedHeadlights = false;
        window.dispatchEvent(
          new CustomEvent("webizen:headlights-toggle", {
            detail: {
              source: "time-of-day-auto",
              suggested: true,
              active: false,
              preset: spec.preset,
            },
          })
        );
      }
    }

    return spec;
  }

  const onPillClick = () => {
    applyAudioEnabled(!audioEnabled, { emitEvent: true });
  };

  const onAudioToggle = (e) => {
    if (suppressingAudioToggleEcho) return;
    const d = e?.detail;
    if (!d || typeof d !== "object") return;
    const next = typeof d.enabled === "boolean" ? d.enabled : !audioEnabled;
    applyAudioEnabled(next, { emitEvent: false, volume: d.volume });
  };

  const onVehicleHorn = (e) => {
    const d = e?.detail;
    if (!d || typeof d !== "object") return;
    setHornState(Boolean(d.active));
  };

  const onTimeOfDay = (e) => {
    const d = e?.detail;
    if (!d || typeof d !== "object") return;
    if (d.source === "audio-engine-t") return;
    const incoming = d.preset || d.id;
    if (typeof incoming === "string" && incoming) {
      timePreset = normalizeTimePreset(incoming);
      publishTimeOfDaySnapshot();
      syncUi();
    }
  };

  const onWildlifeProximity = (e) => {
    const d = e?.detail;
    if (!d || !audioEnabled) return;
    const nowMs = performance.now();
    if (nowMs - lastProximityBirdMs < 4000) return;
    if (Number.isFinite(d.distance_m) && d.distance_m <= 28) {
      lastProximityBirdMs = nowMs;
      const pan = Number.isFinite(d.pan) ? d.pan : null;
      triggerBirdOrNightCall(pan, d.yielding ? 0.65 : 1.0);
    }
  };

  const onKeyDown = (e) => {
    if (!e || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.code !== "KeyT" && e.key !== "t" && e.key !== "T") return;
    if (isEditableFocused(e.target) || isAnyModalOpen()) return;
    const next = cycleTimeOfDayPreset(timePreset);
    applyTimePreset(next, { emit: true, suggestLights: true });
  };

  pill.addEventListener("click", onPillClick);
  window.addEventListener("webizen:audio-toggle", onAudioToggle);
  window.addEventListener("webizen:vehicle-horn", onVehicleHorn);
  window.addEventListener("webizen:time-of-day", onTimeOfDay);
  window.addEventListener("webizen:wildlife-proximity", onWildlifeProximity);
  window.addEventListener("keydown", onKeyDown);

  publishTimeOfDaySnapshot();
  syncUi();

  activeAudioHandle = {
    pill,
    isEnabled: () => audioEnabled,
    getTimePreset: () => timePreset,
    setAudioEnabled: (enabled, volume) =>
      applyAudioEnabled(Boolean(enabled), { emitEvent: true, volume }),
    setTimePreset: (preset, opts = {}) =>
      applyTimePreset(preset, {
        emit: opts.emit !== false,
        suggestLights: opts.suggestLights !== false,
      }),
    cycleTimeOfDay: () =>
      applyTimePreset(cycleTimeOfDayPreset(timePreset), {
        emit: true,
        suggestLights: true,
      }),
    syncLayout: syncUi,
    destroy() {
      destroyed = true;
      stopLoop();
      window.clearTimeout(birdTimerId);
      window.clearTimeout(hornSafetyTimer);
      pill.removeEventListener("click", onPillClick);
      window.removeEventListener("webizen:audio-toggle", onAudioToggle);
      window.removeEventListener("webizen:vehicle-horn", onVehicleHorn);
      window.removeEventListener("webizen:time-of-day", onTimeOfDay);
      window.removeEventListener("webizen:wildlife-proximity", onWildlifeProximity);
      window.removeEventListener("keydown", onKeyDown);
      if (ctx) {
        try {
          ctx.close();
        } catch {
          // ignore close errors
        }
        ctx = null;
      }
      if (ownedWrap && wrap.parentNode) {
        wrap.parentNode.removeChild(wrap);
      }
      activeAudioHandle = null;
    },
  };

  return activeAudioHandle;
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initOpenWorldAudio(), {
      once: true,
    });
  } else {
    initOpenWorldAudio();
  }
}
