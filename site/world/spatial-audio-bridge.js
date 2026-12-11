// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Opt-in spatial WebAudio bridge enforcing AcousticSPLCap <= -6.0 dBFS and -12 dB narrator ducking.

const MANIFEST_URL = "/production/world-expansion-neural/audio/audio-cues.json";
const MAX_MASTER_GAIN = 0.50; // <= -6.02 dBFS ceiling
const NARRATOR_DUCK_GAIN = Math.pow(10, -12.0 / 20.0); // -12 dB (~0.251)
const BIRD_CHORUS_IDS = [
  "magpie-carol", "kookaburra-chorus", "fairywren-trill",
  "currawong-call", "cockatoo-screech", "raven-caw",
];

let ctx = null, masterGain = null, duckGain = null, limiter = null;
let manifest = null, manifestPromise = null;
let enabled = false, chorusOn = false, chorusTimer = null;
const bufferCache = new Map();

function ensureGraph() {
  if (ctx) return ctx;
  const AC = globalThis.AudioContext || globalThis.webkitAudioContext;
  if (!AC) return null;
  ctx = new AC();
  masterGain = ctx.createGain();
  masterGain.gain.value = MAX_MASTER_GAIN;
  duckGain = ctx.createGain();
  duckGain.gain.value = 1.0;
  limiter = ctx.createDynamicsCompressor();
  limiter.threshold.value = -6.0;
  limiter.knee.value = 0.0;
  limiter.ratio.value = 20.0;
  limiter.attack.value = 0.002;
  limiter.release.value = 0.12;
  masterGain.connect(duckGain).connect(limiter).connect(ctx.destination);
  return ctx;
}

async function loadManifest() {
  if (manifest) return manifest;
  if (!manifestPromise) {
    manifestPromise = fetch(MANIFEST_URL).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  }
  manifest = await manifestPromise;
  return manifest;
}

function resolveCue(detail = {}) {
  if (!manifest) return null;
  let id = detail.cueId || detail.id;
  if (!id && detail.slug && manifest.slug_index?.[detail.slug]) {
    const entry = manifest.slug_index[detail.slug];
    id = (detail.clip && entry.skl1_triggers?.[detail.clip]) || entry.cue_id;
  }
  return manifest.cues?.find((c) => c.id === id) || null;
}

async function getBuffer(url) {
  if (bufferCache.has(url)) return bufferCache.get(url);
  const res = await fetch(url);
  if (!res.ok) return null;
  const buf = await ensureGraph().decodeAudioData(await res.arrayBuffer());
  bufferCache.set(url, buf);
  return buf;
}

export async function unlock() {
  const ac = ensureGraph();
  if (!ac) return false;
  if (ac.state === "suspended") await ac.resume();
  await loadManifest();
  return ac.state === "running";
}

export function setNarratorDuck(active) {
  if (!duckGain || !ctx) return;
  const target = active ? NARRATOR_DUCK_GAIN : 1.0;
  duckGain.gain.setTargetAtTime(target, ctx.currentTime, 0.08);
}

export function setMasterVolume(level) {
  if (!masterGain || !ctx) return;
  const clamped = Math.max(0.0, Math.min(MAX_MASTER_GAIN, Number(level) || 0));
  masterGain.gain.setTargetAtTime(clamped, ctx.currentTime, 0.05);
}

export async function playCue(detail = {}) {
  if (!enabled && !detail.force) return false;
  if (!(await unlock())) return false;
  const cue = resolveCue(detail);
  if (!cue) return false;
  const buf = await getBuffer(cue.url);
  if (!buf) return false;
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.loop = Boolean(detail.loop ?? cue.loop);
  const cueGain = ctx.createGain();
  cueGain.gain.value = Math.max(0.0, Math.min(1.0, detail.gain ?? 0.75));
  if (Array.isArray(detail.position) && detail.position.length === 3) {
    const p = ctx.createPanner();
    p.panningModel = "HRTF";
    p.distanceModel = "inverse";
    p.refDistance = cue.ref_distance_m ?? 4.0;
    p.maxDistance = cue.attenuation_radius_m ?? 45.0;
    p.positionX.value = detail.position[0];
    p.positionY.value = detail.position[1];
    p.positionZ.value = detail.position[2];
    src.connect(cueGain).connect(p).connect(masterGain);
  } else {
    src.connect(cueGain).connect(masterGain);
  }
  src.start();
  return true;
}

function scheduleChorus() {
  clearTimeout(chorusTimer);
  if (!enabled || !chorusOn) return;
  const delayMs = 12000 + Math.random() * 14000;
  chorusTimer = setTimeout(() => {
    if (!enabled || !chorusOn) return;
    const cueId = BIRD_CHORUS_IDS[Math.floor(Math.random() * BIRD_CHORUS_IDS.length)];
    const angle = Math.random() * Math.PI * 2;
    const r = 10 + Math.random() * 18;
    playCue({ cueId, gain: 0.45, position: [Math.cos(angle) * r, 5.0, Math.sin(angle) * r] });
    scheduleChorus();
  }, delayMs);
}

export async function setEnabled(on, { chorus = false } = {}) {
  enabled = Boolean(on);
  chorusOn = enabled && Boolean(chorus);
  if (enabled) await unlock();
  if (chorusOn) scheduleChorus();
  else clearTimeout(chorusTimer);
  return enabled;
}

if (typeof window !== "undefined") {
  const onGesture = () => { if (enabled) unlock(); };
  window.addEventListener("pointerdown", onGesture, { passive: true });
  window.addEventListener("keydown", onGesture, { passive: true });
  window.addEventListener("webizen:play-audio-cue", (e) => { playCue(e.detail || {}); });
  window.addEventListener("webizen:narrator-state", (e) => { setNarratorDuck(Boolean(e.detail?.speaking)); });
  window.addEventListener("webizen:ambient-audio-toggle", (e) => {
    setEnabled(Boolean(e.detail?.enabled), { chorus: Boolean(e.detail?.chorus ?? e.detail?.enabled) });
  });
  window.WebizenSpatialAudio = { unlock, playCue, setEnabled, setNarratorDuck, setMasterVolume };
}
