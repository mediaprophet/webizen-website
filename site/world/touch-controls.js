/*
 * Webizen Open-World — Mobile Touch Controls & Accessibility Layer (OW-11)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 */

const PACK_LABELS = {
  "civics-welfare": "Civics Welfare",
  "qualiadb-showcase": "QualiaDB Showcase",
  "ecopunk-biosphere": "Ecopunk Biosphere",
  "free-roam": "Free Roam",
};

const WALK_KEY_MAP = {
  w: "KeyW",
  a: "KeyA",
  s: "KeyS",
  d: "KeyD",
};

let activeTouchHandle = null;

function formatPackLabel(packId) {
  if (!packId || typeof packId !== "string") return "Free Roam";
  if (PACK_LABELS[packId]) return PACK_LABELS[packId];
  return packId
    .split("-")
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

function formatDistanceMeters(meters) {
  if (!Number.isFinite(meters) || meters < 0) return "";
  if (meters >= 1000) return `${(meters / 1000).toFixed(1)} km`;
  return `${Math.round(meters)} m`;
}

function clamp(val, min, max) {
  return Math.max(min, Math.min(max, val));
}

function readVehicleState() {
  if (typeof window === "undefined") return null;
  const v = window.__webizenVehicleState;
  if (!v || typeof v !== "object") return null;

  const driving = typeof v.driving === "boolean" ? v.driving : Boolean(v.active);
  const hitched = typeof v.hitched === "boolean" ? v.hitched : Boolean(v.hitch_attached);
  const trailerPresent =
    typeof v.trailer_present === "boolean" ? v.trailer_present : hitched;
  const speedKmh = Number.isFinite(v.speed_kmh) ? v.speed_kmh : 0;

  return {
    driving,
    hitched,
    trailer_present: trailerPresent,
    camp_deployed: Boolean(v.camp_deployed),
    speed_kmh: speedKmh,
    parked: !driving || Math.abs(speedKmh) < 1,
  };
}

function emitBridge(name, detail) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(`webizen:${name}`, { detail }));
}

function dispatchSyntheticKey(type, key) {
  if (typeof document === "undefined") return;
  const lower = key.toLowerCase();
  const code = WALK_KEY_MAP[lower] || `Key${lower.toUpperCase()}`;
  document.dispatchEvent(
    new KeyboardEvent(type, {
      key: lower,
      code,
      bubbles: true,
      cancelable: true,
    })
  );
}

function isElementVisible(el) {
  if (!el || el.hidden) return false;
  if (typeof window === "undefined" || typeof window.getComputedStyle !== "function") {
    return !el.hidden;
  }
  const cs = window.getComputedStyle(el);
  return cs.display !== "none" && cs.visibility !== "hidden" && cs.opacity !== "0";
}

function anyModalOpen() {
  if (typeof document === "undefined") return false;
  const candidates = [
    document.getElementById("webizen-world-map-modal"),
    document.getElementById("webizen-civics-panel"),
    document.getElementById("creation-loader"),
    ...document.querySelectorAll(".ow-modal, .ow-backdrop"),
  ];
  for (const el of candidates) {
    if (el && isElementVisible(el)) return true;
  }
  return false;
}

function ensureLiveRegion() {
  let live = document.getElementById("webizen-a11y-live");
  if (live) return live;
  live = document.createElement("div");
  live.id = "webizen-a11y-live";
  live.className = "wtouch-sr-only";
  live.setAttribute("aria-live", "polite");
  live.setAttribute("aria-atomic", "true");
  live.setAttribute("role", "status");
  document.body.appendChild(live);
  return live;
}

function createControlsMarkup() {
  const root = document.createElement("div");
  root.id = "webizen-touch-controls-root";
  root.setAttribute("role", "region");
  root.setAttribute("aria-label", "Touch driving, walking and world controls");

  root.innerHTML = `
    <div class="wtouch-left-zone">
      <span class="wtouch-zone-caption" data-role="left-caption">Walk</span>

      <div
        class="wtouch-walk-pad"
        data-role="walk-pad"
        role="group"
        aria-label="Walk directional pad"
      >
        <div class="wtouch-walk-compass" aria-hidden="true"></div>
        <span class="wtouch-walk-dir" data-dir="n" aria-hidden="true">W</span>
        <span class="wtouch-walk-dir" data-dir="s" aria-hidden="true">S</span>
        <span class="wtouch-walk-dir" data-dir="w" aria-hidden="true">A</span>
        <span class="wtouch-walk-dir" data-dir="e" aria-hidden="true">D</span>
        <div class="wtouch-walk-knob" data-role="walk-knob" aria-hidden="true"></div>
      </div>

      <div
        class="wtouch-steer-pad"
        data-role="steer-pad"
        role="slider"
        tabindex="0"
        aria-label="Vehicle steering"
        aria-valuemin="-1"
        aria-valuemax="1"
        aria-valuenow="0"
        aria-valuetext="Centered"
        hidden
      >
        <div class="wtouch-steer-track" aria-hidden="true">
          <div class="wtouch-steer-center-tick"></div>
        </div>
        <div class="wtouch-steer-labels" aria-hidden="true">
          <span>L</span>
          <span>R</span>
        </div>
        <div class="wtouch-steer-knob" data-role="steer-knob" aria-hidden="true"></div>
      </div>
    </div>

    <div class="wtouch-action-bar" role="toolbar" aria-label="Quick world actions">
      <button type="button" class="wtouch-action-btn" data-action="drive" aria-pressed="false" aria-label="Enter or exit vehicle (F)">
        <span data-role="drive-label">Drive</span>
        <span class="wtouch-action-kbd" aria-hidden="true">F</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="hitch" aria-pressed="false" aria-label="Hitch or unhitch trailer (H)" hidden>
        <span data-role="hitch-label">Hitch</span>
        <span class="wtouch-action-kbd" aria-hidden="true">H</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="camp" aria-pressed="false" aria-label="Deploy or pack camp (K)">
        <span data-role="camp-label">Camp</span>
        <span class="wtouch-action-kbd" aria-hidden="true">K</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="camera" aria-label="Cycle driving camera (C)" hidden>
        <span>Cam</span>
        <span class="wtouch-action-kbd" aria-hidden="true">C</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="map" aria-label="Open world map (M)">
        <span>Map</span>
        <span class="wtouch-action-kbd" aria-hidden="true">M</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="pack" aria-label="Switch world pack (P)">
        <span>Packs</span>
        <span class="wtouch-action-kbd" aria-hidden="true">P</span>
      </button>
      <button type="button" class="wtouch-action-btn" data-action="journal" aria-label="Open field journal (J)">
        <span>Journal</span>
        <span class="wtouch-action-kbd" aria-hidden="true">J</span>
      </button>
    </div>

    <div class="wtouch-right-zone" data-role="right-zone" hidden>
      <div class="wtouch-pedals-row">
        <button
          type="button"
          class="wtouch-pedal-btn wtouch-pedal-handbrake"
          data-pedal="handbrake"
          aria-pressed="false"
          aria-label="Handbrake"
        >
          <span>Park</span>
          <span class="wtouch-pedal-sub">Hold</span>
        </button>
        <button
          type="button"
          class="wtouch-pedal-btn wtouch-pedal-brake"
          data-pedal="brake"
          aria-pressed="false"
          aria-label="Brake or Reverse"
        >
          <span>Brake</span>
          <span class="wtouch-pedal-sub">Rev</span>
        </button>
        <button
          type="button"
          class="wtouch-pedal-btn wtouch-pedal-throttle"
          data-pedal="throttle"
          aria-pressed="false"
          aria-label="Throttle"
        >
          <span>Go</span>
          <span class="wtouch-pedal-sub">Drive</span>
        </button>
      </div>
    </div>
  `;

  return root;
}

function createOptInButton() {
  const btn = document.createElement("button");
  btn.id = "webizen-touch-optin-btn";
  btn.type = "button";
  btn.setAttribute("aria-pressed", "false");
  btn.setAttribute("aria-label", "Toggle touch controls overlay");
  btn.title = "Toggle on-screen touch controls";
  btn.textContent = "Touch HUD";
  return btn;
}

export function initTouchControls(options = {}) {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return null;
  }
  if (activeTouchHandle) return activeTouchHandle;

  const existingRoot = document.getElementById("webizen-touch-controls-root");
  const root = existingRoot || createControlsMarkup();
  if (!existingRoot) {
    document.body.appendChild(root);
  }

  const existingOptIn = document.getElementById("webizen-touch-optin-btn");
  const optInBtn = existingOptIn || createOptInButton();
  if (!existingOptIn && options.showOptInToggle !== false) {
    document.body.appendChild(optInBtn);
  }

  const liveRegion = ensureLiveRegion();

  const q = (role) => root.querySelector(`[data-role="${role}"]`);
  const qa = (action) => root.querySelector(`[data-action="${action}"]`);
  const qp = (pedal) => root.querySelector(`[data-pedal="${pedal}"]`);

  const els = {
    leftZone: root.querySelector(".wtouch-left-zone"),
    leftCaption: q("left-caption"),
    walkPad: q("walk-pad"),
    walkKnob: q("walk-knob"),
    steerPad: q("steer-pad"),
    steerKnob: q("steer-knob"),
    actionBar: root.querySelector(".wtouch-action-bar"),
    rightZone: q("right-zone"),
    btnDrive: qa("drive"),
    driveLabel: q("drive-label"),
    btnHitch: qa("hitch"),
    hitchLabel: q("hitch-label"),
    btnCamp: qa("camp"),
    campLabel: q("camp-label"),
    btnCamera: qa("camera"),
    btnMap: qa("map"),
    btnPack: qa("pack"),
    btnJournal: qa("journal"),
    btnThrottle: qp("throttle"),
    btnBrake: qp("brake"),
    btnHandbrake: qp("handbrake"),
  };

  let destroyed = false;
  let manualOverride = null; // null = auto, true = pinned on, false = pinned off
  let lastTouchMs = 0;
  let lastDriving = null;
  let lastCampDeployed = null;
  let lastCampAnnouncedAt = 0;

  // Input states
  const walkKeys = { w: false, a: false, s: false, d: false };
  let walkPointerId = null;
  let steerPointerId = null;
  const pedalState = {
    throttle: 0,
    brake: 0,
    steer: 0,
    handbrake: false,
  };
  const pedalPointers = {
    throttle: null,
    brake: null,
    handbrake: null,
  };

  // A11y announcement queue with anti-spam deduplication
  let lastAnnouncedText = "";
  let lastAnnouncedAt = 0;
  let pendingAnnounceTimer = 0;
  let pendingAnnounceText = "";

  function announce(text, { force = false } = {}) {
    if (destroyed || !text || typeof text !== "string") return;
    const clean = text.trim();
    if (!clean) return;
    const now = Date.now();
    if (!force && clean === lastAnnouncedText && now - lastAnnouncedAt < 2500) {
      return;
    }
    pendingAnnounceText = clean;
    if (pendingAnnounceTimer) {
      window.clearTimeout(pendingAnnounceTimer);
    }
    pendingAnnounceTimer = window.setTimeout(() => {
      pendingAnnounceTimer = 0;
      if (destroyed || !pendingAnnounceText) return;
      lastAnnouncedText = pendingAnnounceText;
      lastAnnouncedAt = Date.now();
      // Clear briefly if repeating identical message after cooldown
      if (liveRegion.textContent === pendingAnnounceText) {
        liveRegion.textContent = "";
      }
      liveRegion.textContent = pendingAnnounceText;
      pendingAnnounceText = "";
    }, 110);
  }

  function isCoarsePointer() {
    return (
      typeof window.matchMedia === "function" &&
      window.matchMedia("(pointer: coarse)").matches
    );
  }

  function setTouchLayerVisible(visible) {
    document.documentElement.classList.toggle("webizen-touch-active", visible);
    root.classList.toggle("webizen-touch-active", visible);
    document.documentElement.classList.toggle("webizen-desktop-input", !visible);
    if (optInBtn) {
      optInBtn.setAttribute("aria-pressed", String(visible));
    }
  }

  // Initialize visibility based on coarse pointer or explicit option
  if (typeof options.initialVisible === "boolean") {
    manualOverride = options.initialVisible;
    setTouchLayerVisible(options.initialVisible);
  } else {
    const coarse = isCoarsePointer();
    document.documentElement.classList.toggle("webizen-touch-active", coarse);
    root.classList.toggle("webizen-touch-active", coarse);
    document.documentElement.classList.remove("webizen-desktop-input");
    if (optInBtn) {
      optInBtn.setAttribute("aria-pressed", String(coarse));
    }
  }

  function emitPedalState() {
    emitBridge("pedal-input", {
      throttle: pedalState.throttle,
      brake: pedalState.brake,
      steer: Number(pedalState.steer.toFixed(3)),
      handbrake: pedalState.handbrake,
    });
  }

  function resetWalkKeys() {
    walkPointerId = null;
    els.walkPad?.classList.remove("is-active");
    if (els.walkKnob) {
      els.walkKnob.style.transform = "translate3d(0, 0, 0)";
    }
    for (const k of Object.keys(walkKeys)) {
      if (walkKeys[k]) {
        walkKeys[k] = false;
        dispatchSyntheticKey("keyup", k);
      }
    }
  }

  function resetSteer() {
    steerPointerId = null;
    els.steerPad?.classList.remove("is-active");
    if (els.steerKnob) {
      els.steerKnob.style.transform = "translate3d(0, 0, 0)";
    }
    if (els.steerPad) {
      els.steerPad.setAttribute("aria-valuenow", "0");
      els.steerPad.setAttribute("aria-valuetext", "Centered");
    }
    if (pedalState.steer !== 0) {
      pedalState.steer = 0;
      emitPedalState();
    }
  }

  function resetPedals() {
    let changed = false;
    for (const name of ["throttle", "brake", "handbrake"]) {
      pedalPointers[name] = null;
      const btn =
        name === "throttle"
          ? els.btnThrottle
          : name === "brake"
            ? els.btnBrake
            : els.btnHandbrake;
      if (btn) btn.setAttribute("aria-pressed", "false");
    }
    if (pedalState.throttle !== 0) {
      pedalState.throttle = 0;
      changed = true;
    }
    if (pedalState.brake !== 0) {
      pedalState.brake = 0;
      changed = true;
    }
    if (pedalState.handbrake !== false) {
      pedalState.handbrake = false;
      changed = true;
    }
    if (pedalState.steer !== 0) {
      pedalState.steer = 0;
      changed = true;
    }
    steerPointerId = null;
    els.steerPad?.classList.remove("is-active");
    if (els.steerKnob) {
      els.steerKnob.style.transform = "translate3d(0, 0, 0)";
    }
    if (els.steerPad) {
      els.steerPad.setAttribute("aria-valuenow", "0");
      els.steerPad.setAttribute("aria-valuetext", "Centered");
    }
    if (changed) {
      emitPedalState();
    }
  }

  function resetAllInputs() {
    resetWalkKeys();
    resetPedals();
  }

  // ---------- Walk Directional Pad (On Foot) ----------

  function updateWalkFromPointer(clientX, clientY) {
    if (!els.walkPad || !els.walkKnob) return;
    const rect = els.walkPad.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const maxRadius = Math.max(24, rect.width * 0.34);

    let dx = clientX - cx;
    let dy = clientY - cy;
    const dist = Math.hypot(dx, dy);
    if (dist > maxRadius && dist > 0) {
      const scale = maxRadius / dist;
      dx *= scale;
      dy *= scale;
    }

    els.walkKnob.style.transform = `translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0)`;

    const nx = dx / maxRadius;
    const ny = dy / maxRadius;
    const threshold = 0.28;

    const nextKeys = {
      w: ny < -threshold,
      s: ny > threshold,
      a: nx < -threshold,
      d: nx > threshold,
    };

    for (const k of Object.keys(walkKeys)) {
      if (walkKeys[k] !== nextKeys[k]) {
        walkKeys[k] = nextKeys[k];
        dispatchSyntheticKey(nextKeys[k] ? "keydown" : "keyup", k);
      }
    }

    if (typeof options.onWalkInput === "function") {
      options.onWalkInput({ x: nx, y: ny, keys: { ...nextKeys } });
    }
  }

  function onWalkPointerDown(e) {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    if (walkPointerId !== null) return;
    e.preventDefault();
    walkPointerId = e.pointerId;
    els.walkPad.classList.add("is-active");
    try {
      els.walkPad.setPointerCapture(e.pointerId);
    } catch {
      // Ignore synthetic/headless capture errors
    }
    updateWalkFromPointer(e.clientX, e.clientY);
  }

  function onWalkPointerMove(e) {
    if (e.pointerId !== walkPointerId) return;
    e.preventDefault();
    updateWalkFromPointer(e.clientX, e.clientY);
  }

  function onWalkPointerEnd(e) {
    if (e.pointerId !== walkPointerId) return;
    resetWalkKeys();
  }

  // ---------- Smooth Steering Pad (Driving) ----------

  function applySteerValue(rawSteer) {
    const clamped = clamp(rawSteer, -1, 1);
    const steer = Math.abs(clamped) < 0.06 ? 0 : clamped;

    if (els.steerPad && els.steerKnob) {
      const rect = els.steerPad.getBoundingClientRect();
      const travel = Math.max(24, rect.width / 2 - 28);
      els.steerKnob.style.transform = `translate3d(${(steer * travel).toFixed(1)}px, 0, 0)`;
      els.steerPad.setAttribute("aria-valuenow", steer.toFixed(2));
      const pct = Math.round(Math.abs(steer) * 100);
      const dirText =
        steer === 0 ? "Centered" : steer < 0 ? `Left ${pct}%` : `Right ${pct}%`;
      els.steerPad.setAttribute("aria-valuetext", dirText);
    }

    if (Math.abs(pedalState.steer - steer) >= 0.005 || (steer === 0 && pedalState.steer !== 0)) {
      pedalState.steer = steer;
      emitPedalState();
    }
  }

  function updateSteerFromPointer(clientX) {
    if (!els.steerPad) return;
    const rect = els.steerPad.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const halfSpan = Math.max(28, rect.width / 2 - 24);
    applySteerValue((clientX - cx) / halfSpan);
  }

  function onSteerPointerDown(e) {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    if (steerPointerId !== null) return;
    e.preventDefault();
    steerPointerId = e.pointerId;
    els.steerPad.classList.add("is-active");
    try {
      els.steerPad.setPointerCapture(e.pointerId);
    } catch {
      // Ignore synthetic/headless capture errors
    }
    updateSteerFromPointer(e.clientX);
  }

  function onSteerPointerMove(e) {
    if (e.pointerId !== steerPointerId) return;
    e.preventDefault();
    updateSteerFromPointer(e.clientX);
  }

  function onSteerPointerEnd(e) {
    if (e.pointerId !== steerPointerId) return;
    resetSteer();
  }

  function onSteerKeyDown(e) {
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      applySteerValue(clamp(pedalState.steer - 0.25, -1, 1));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      applySteerValue(clamp(pedalState.steer + 0.25, -1, 1));
    } else if (e.key === "Home" || e.key === "0") {
      e.preventDefault();
      applySteerValue(0);
    }
  }

  // ---------- Tactile Driving Pedals (Pointer-Safe) ----------

  function bindPedalButton(btn, name) {
    if (!btn) return;

    const setActive = (active) => {
      btn.setAttribute("aria-pressed", String(active));
      if (name === "handbrake") {
        if (pedalState.handbrake !== active) {
          pedalState.handbrake = active;
          emitPedalState();
        }
      } else {
        const val = active ? 1 : 0;
        if (pedalState[name] !== val) {
          pedalState[name] = val;
          emitPedalState();
        }
      }
    };

    const onDown = (e) => {
      if (e.button !== 0 && e.pointerType === "mouse") return;
      if (pedalPointers[name] !== null) return;
      e.preventDefault();
      pedalPointers[name] = e.pointerId;
      try {
        btn.setPointerCapture(e.pointerId);
      } catch {
        // Ignore capture errors
      }
      setActive(true);
    };

    const onUp = (e) => {
      if (pedalPointers[name] !== e.pointerId) return;
      pedalPointers[name] = null;
      setActive(false);
    };

    btn.addEventListener("pointerdown", onDown);
    btn.addEventListener("pointerup", onUp);
    btn.addEventListener("pointercancel", onUp);
    btn.addEventListener("lostpointercapture", onUp);

    return () => {
      btn.removeEventListener("pointerdown", onDown);
      btn.removeEventListener("pointerup", onUp);
      btn.removeEventListener("pointercancel", onUp);
      btn.removeEventListener("lostpointercapture", onUp);
    };
  }

  // ---------- Contextual Action Bar ----------

  function onActionClick(e) {
    const btn = e.target.closest("[data-action]");
    if (!btn) return;
    const action = btn.dataset.action;

    if (action === "drive") {
      emitBridge("drive-toggle", { source: "touch-controls" });
    } else if (action === "hitch") {
      emitBridge("hitch-toggle", { source: "touch-controls" });
    } else if (action === "camp") {
      emitBridge("camp-deploy-toggle", {});
    } else if (action === "camera") {
      emitBridge("drive-camera-toggle", {});
    } else if (action === "map") {
      resetAllInputs();
      emitBridge("map-toggle", { open: true });
    } else if (action === "pack") {
      resetAllInputs();
      dispatchSyntheticKey("keydown", "p");
    } else if (action === "journal") {
      resetAllInputs();
      emitBridge("journal-toggle", { open: true });
    }
  }

  // ---------- Non-Overlapping Responsive Clearance ----------

  function syncLayoutClearance() {
    if (destroyed) return;
    const vw = window.innerWidth || 390;
    const vh = window.innerHeight || 844;

    const modalOpen = anyModalOpen();
    root.dataset.modalOpen = modalOpen ? "true" : "false";
    if (optInBtn) {
      optInBtn.dataset.modalOpen = modalOpen ? "true" : "false";
    }
    if (modalOpen) {
      resetAllInputs();
    }

    const radar = document.getElementById("webizen-hud-radar-root");
    const civicsLauncher = document.getElementById("webizen-civics-launcher");
    const cleanView = document.documentElement.classList.contains("clean-view");

    let radarRect = null;
    if (!cleanView && radar && isElementVisible(radar)) {
      radarRect = radar.getBoundingClientRect();
    }

    let civicsBottomClearance = 14;
    if (!cleanView && civicsLauncher && isElementVisible(civicsLauncher)) {
      const cr = civicsLauncher.getBoundingClientRect();
      civicsBottomClearance = Math.max(14, Math.ceil(vh - cr.top + 10));
    }

    const shortLandscape = vh <= 480 && vw >= 660;
    const radarExpanded = Boolean(radarRect && radarRect.height > 80);
    const landscapeShift = Boolean(shortLandscape && radarExpanded);
    root.dataset.landscapeShift = landscapeShift ? "true" : "false";

    let leftBottom = 16;
    let rightBottom = civicsBottomClearance;

    if (radarRect) {
      const radarTopClear = Math.max(16, Math.ceil(vh - radarRect.top + 12));
      if (landscapeShift) {
        leftBottom = 14;
        root.style.setProperty("--wtouch-radar-right", `${Math.ceil(radarRect.right)}px`);
      } else {
        leftBottom = radarTopClear;
      }

      // If radar spans across the right side (e.g. mobile 390x844 expanded), push right pedals above it
      if (radarRect.right > vw * 0.52) {
        rightBottom = Math.max(rightBottom, radarTopClear);
      }
    }

    root.style.setProperty("--wtouch-left-bottom", `${leftBottom}px`);
    root.style.setProperty("--wtouch-right-bottom", `${rightBottom}px`);

    const rightControlsHeight = lastDriving ? 88 : 0;
    const leftControlsHeight = lastDriving ? 94 : 0;
    const actionBottom = Math.max(
      rightBottom + rightControlsHeight,
      leftBottom + leftControlsHeight,
      68
    );
    root.style.setProperty("--wtouch-action-bottom", `${actionBottom}px`);

    if (optInBtn) {
      optInBtn.style.setProperty("--wtouch-right-bottom", `${rightBottom}px`);
    }
  }

  // ---------- Vehicle & Mode State Sync ----------

  function syncModeUI() {
    if (destroyed) return;
    const veh = readVehicleState() || {
      driving: false,
      hitched: false,
      trailer_present: false,
      camp_deployed: false,
      speed_kmh: 0,
      parked: true,
    };

    if (lastDriving !== veh.driving) {
      // Clear held walk keys or driving pedals when switching between walk & drive
      resetAllInputs();
      lastDriving = veh.driving;
    }

    // Track camp deployment transition if host mutated state directly without event payload
    if (lastCampDeployed !== null && lastCampDeployed !== veh.camp_deployed) {
      if (Date.now() - lastCampAnnouncedAt > 600) {
        announce(veh.camp_deployed ? "Camp deployed." : "Camp packed.");
      }
    }
    lastCampDeployed = veh.camp_deployed;
    root.dataset.driving = veh.driving ? "true" : "false";

    // Left thumb pad: Steer when driving, Walk when on foot
    if (els.walkPad) els.walkPad.hidden = veh.driving;
    if (els.steerPad) els.steerPad.hidden = !veh.driving;
    if (els.leftCaption) {
      els.leftCaption.textContent = veh.driving ? "Steer" : "Walk";
    }

    // Right thumb pedals: only when driving
    if (els.rightZone) els.rightZone.hidden = !veh.driving;

    // Contextual action bar buttons
    if (els.btnDrive) {
      els.btnDrive.setAttribute("aria-pressed", String(veh.driving));
      if (els.driveLabel) {
        els.driveLabel.textContent = veh.driving ? "Exit" : "Drive";
      }
    }

    const showHitch = veh.trailer_present || veh.hitched;
    if (els.btnHitch) {
      els.btnHitch.hidden = !showHitch;
      els.btnHitch.setAttribute("aria-pressed", String(veh.hitched));
      if (els.hitchLabel) {
        els.hitchLabel.textContent = veh.hitched ? "Unhitch" : "Hitch";
      }
    }

    const showCamp = veh.parked || veh.camp_deployed;
    if (els.btnCamp) {
      els.btnCamp.hidden = !showCamp;
      els.btnCamp.setAttribute("aria-pressed", String(veh.camp_deployed));
      if (els.campLabel) {
        els.campLabel.textContent = veh.camp_deployed ? "Pack" : "Camp";
      }
    }

    if (els.btnCamera) {
      els.btnCamera.hidden = !veh.driving;
    }

    syncLayoutClearance();
  }

  // ---------- Bridge Event Announcements & Sync ----------

  const onWaypointSet = (e) => {
    const d = e?.detail;
    if (!d) return;
    if (d.clear) {
      announce("GPS waypoint cleared.");
      return;
    }
    const label = typeof d.label === "string" && d.label.trim() ? d.label.trim() : "Destination";
    const dist = formatDistanceMeters(d.distance_m);
    announce(dist ? `GPS waypoint set: ${label}, ${dist}.` : `GPS waypoint set: ${label}.`);
  };

  const onCampDeployToggle = (e) => {
    const d = e?.detail;
    if (!d) return;
    if (typeof d.blocked_reason === "string" && d.blocked_reason.trim()) {
      lastCampAnnouncedAt = Date.now();
      announce(`Camp deploy unavailable: ${d.blocked_reason.trim()}.`);
      return;
    }
    if (typeof d.deployed === "boolean") {
      lastCampAnnouncedAt = Date.now();
      lastCampDeployed = d.deployed;
      if (d.deployed) {
        const bay =
          typeof d.bay_id === "string" && d.bay_id.trim()
            ? ` at ${d.bay_id.trim()}`
            : "";
        announce(`Camp deployed${bay}.`);
      } else {
        announce("Camp packed.");
      }
    }
  };

  const onDecisionReceipt = (e) => {
    const d = e?.detail;
    if (!d) return;
    const verdict = typeof d.verdict === "string" ? d.verdict : "recorded";
    const why = typeof d.why === "string" && d.why.trim() ? ` ${d.why.trim()}` : "";
    announce(`Civics decision ${verdict}.${why}`.trim());
  };

  const onPackSelect = (e) => {
    const packId = e?.detail?.pack_id;
    if (typeof packId === "string" && packId) {
      announce(`World pack switched to ${formatPackLabel(packId)}.`);
    }
  };

  const onStateEvent = () => {
    syncModeUI();
  };

  // ---------- Auto-Show / Auto-Hide Input Detection ----------

  const onGlobalPointerDown = (e) => {
    if (!e.isTrusted) return;
    if (e.pointerType === "touch") {
      lastTouchMs = Date.now();
      if (manualOverride === null) {
        setTouchLayerVisible(true);
      }
    } else if (e.pointerType === "mouse") {
      if (Date.now() - lastTouchMs < 900) return;
      // Do not auto-hide when clicking the opt-in toggle itself
      if (optInBtn && (e.target === optInBtn || optInBtn.contains(e.target))) return;
      if (manualOverride === null) {
        resetAllInputs();
        setTouchLayerVisible(false);
      }
    }
  };

  const onGlobalKeyDown = (e) => {
    if (!e.isTrusted) return;
    if (manualOverride !== null) return;
    const k = typeof e.key === "string" ? e.key.toLowerCase() : "";
    const isNavOrDriveKey =
      ["w", "a", "s", "d", "arrowup", "arrowdown", "arrowleft", "arrowright", " "].includes(k);
    if (isNavOrDriveKey) {
      resetAllInputs();
      setTouchLayerVisible(false);
    }
  };

  const onOptInClick = () => {
    const currentlyActive =
      document.documentElement.classList.contains("webizen-touch-active");
    const next = !currentlyActive;
    manualOverride = next;
    if (!next) resetAllInputs();
    setTouchLayerVisible(next);
    syncLayoutClearance();
    announce(next ? "Touch controls enabled." : "Touch controls hidden.");
  };

  const onWindowBlurOrHide = () => {
    resetAllInputs();
  };

  const onVisibilityChange = () => {
    if (document.hidden) {
      resetAllInputs();
    }
  };

  // ---------- Attach Listeners & Observers ----------

  els.walkPad?.addEventListener("pointerdown", onWalkPointerDown);
  els.walkPad?.addEventListener("pointermove", onWalkPointerMove);
  els.walkPad?.addEventListener("pointerup", onWalkPointerEnd);
  els.walkPad?.addEventListener("pointercancel", onWalkPointerEnd);
  els.walkPad?.addEventListener("lostpointercapture", onWalkPointerEnd);

  els.steerPad?.addEventListener("pointerdown", onSteerPointerDown);
  els.steerPad?.addEventListener("pointermove", onSteerPointerMove);
  els.steerPad?.addEventListener("pointerup", onSteerPointerEnd);
  els.steerPad?.addEventListener("pointercancel", onSteerPointerEnd);
  els.steerPad?.addEventListener("lostpointercapture", onSteerPointerEnd);
  els.steerPad?.addEventListener("keydown", onSteerKeyDown);

  const unbindPedals = [
    bindPedalButton(els.btnThrottle, "throttle"),
    bindPedalButton(els.btnBrake, "brake"),
    bindPedalButton(els.btnHandbrake, "handbrake"),
  ].filter(Boolean);

  els.actionBar?.addEventListener("click", onActionClick);
  optInBtn?.addEventListener("click", onOptInClick);

  window.addEventListener("pointerdown", onGlobalPointerDown, { passive: true });
  window.addEventListener("keydown", onGlobalKeyDown, { passive: true });
  window.addEventListener("blur", onWindowBlurOrHide);
  window.addEventListener("pagehide", onWindowBlurOrHide);
  document.addEventListener("visibilitychange", onVisibilityChange);
  window.addEventListener("resize", syncLayoutClearance, { passive: true });

  window.addEventListener("webizen:waypoint-set", onWaypointSet);
  window.addEventListener("webizen:camp-deploy-toggle", onCampDeployToggle);
  window.addEventListener("webizen:decision-receipt", onDecisionReceipt);
  window.addEventListener("webizen:pack-select", onPackSelect);
  window.addEventListener("webizen:drive-toggle", onStateEvent);
  window.addEventListener("webizen:hitch-toggle", onStateEvent);
  window.addEventListener("webizen:map-toggle", syncLayoutClearance);
  window.addEventListener("webizen:journal-toggle", syncLayoutClearance);

  // Observe radar & modal DOM mutations / resizes so layout stays non-overlapping
  let resizeObserver = null;
  if (typeof window.ResizeObserver === "function") {
    resizeObserver = new window.ResizeObserver(() => syncLayoutClearance());
    const radarEl = document.getElementById("webizen-hud-radar-root");
    if (radarEl) resizeObserver.observe(radarEl);
  }

  let layoutRaf = 0;
  const scheduleLayoutClearance = () => {
    if (layoutRaf) return;
    layoutRaf = window.requestAnimationFrame(() => {
      layoutRaf = 0;
      syncLayoutClearance();
    });
  };

  const mutationObserver =
    typeof window.MutationObserver === "function"
      ? new window.MutationObserver((records) => {
          if (
            records.every(
              (r) =>
                root.contains(r.target) ||
                (optInBtn && optInBtn.contains(r.target)) ||
                (liveRegion && liveRegion.contains(r.target))
            )
          ) {
            return;
          }
          scheduleLayoutClearance();
        })
      : null;
  if (mutationObserver) {
    mutationObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    mutationObserver.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["hidden", "class", "style"],
    });
  }

  // Lightweight 10Hz telemetry poll for vehicle mode / parked / trailer transitions
  const pollTimer = window.setInterval(syncModeUI, 100);
  syncModeUI();

  activeTouchHandle = {
    root,
    optInBtn,
    liveRegion,
    announce,
    resetAllInputs,
    syncModeUI,
    syncLayoutClearance,
    setVisible(visible) {
      manualOverride = typeof visible === "boolean" ? visible : null;
      if (visible === false) resetAllInputs();
      if (typeof visible === "boolean") {
        setTouchLayerVisible(visible);
      } else {
        setTouchLayerVisible(isCoarsePointer());
      }
      syncLayoutClearance();
    },
    destroy() {
      destroyed = true;
      resetAllInputs();
      window.clearInterval(pollTimer);
      if (pendingAnnounceTimer) window.clearTimeout(pendingAnnounceTimer);
      resizeObserver?.disconnect();
      mutationObserver?.disconnect();

      els.walkPad?.removeEventListener("pointerdown", onWalkPointerDown);
      els.walkPad?.removeEventListener("pointermove", onWalkPointerMove);
      els.walkPad?.removeEventListener("pointerup", onWalkPointerEnd);
      els.walkPad?.removeEventListener("pointercancel", onWalkPointerEnd);
      els.walkPad?.removeEventListener("lostpointercapture", onWalkPointerEnd);

      els.steerPad?.removeEventListener("pointerdown", onSteerPointerDown);
      els.steerPad?.removeEventListener("pointermove", onSteerPointerMove);
      els.steerPad?.removeEventListener("pointerup", onSteerPointerEnd);
      els.steerPad?.removeEventListener("pointercancel", onSteerPointerEnd);
      els.steerPad?.removeEventListener("lostpointercapture", onSteerPointerEnd);
      els.steerPad?.removeEventListener("keydown", onSteerKeyDown);

      for (const unbind of unbindPedals) unbind();

      els.actionBar?.removeEventListener("click", onActionClick);
      optInBtn?.removeEventListener("click", onOptInClick);

      window.removeEventListener("pointerdown", onGlobalPointerDown);
      window.removeEventListener("keydown", onGlobalKeyDown);
      window.removeEventListener("blur", onWindowBlurOrHide);
      window.removeEventListener("pagehide", onWindowBlurOrHide);
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("resize", syncLayoutClearance);

      window.removeEventListener("webizen:waypoint-set", onWaypointSet);
      window.removeEventListener("webizen:camp-deploy-toggle", onCampDeployToggle);
      window.removeEventListener("webizen:decision-receipt", onDecisionReceipt);
      window.removeEventListener("webizen:pack-select", onPackSelect);
      window.removeEventListener("webizen:drive-toggle", onStateEvent);
      window.removeEventListener("webizen:hitch-toggle", onStateEvent);
      window.removeEventListener("webizen:map-toggle", syncLayoutClearance);
      window.removeEventListener("webizen:journal-toggle", syncLayoutClearance);

      if (!existingRoot && root.parentNode) root.parentNode.removeChild(root);
      if (!existingOptIn && optInBtn.parentNode) optInBtn.parentNode.removeChild(optInBtn);
      activeTouchHandle = null;
    },
  };

  return activeTouchHandle;
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initTouchControls(), {
      once: true,
    });
  } else {
    initTouchControls();
  }
}
