/*
 * Webizen Open-World — Rotating Minimap Radar & Adaptive Driving/Towing/Camp HUD (OW-05)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 */

const WORLD_TILES_URL = "/data/ewm/world-tiles.json";

const PACK_LABELS = {
  "civics-welfare": "Civics Welfare",
  "qualiadb-showcase": "QualiaDB Showcase",
  "ecopunk-biosphere": "Ecopunk Biosphere",
  "free-roam": "Free Roam",
};

const SURFACE_LABELS = {
  bitumen: "Bitumen",
  gravel: "Gravel",
  grass: "Grass",
  silt: "Silt",
  creek_bank: "Creek",
};

const CAMERA_LABELS = {
  ChaseFollow: "Chase",
  WideTowChase: "Wide Tow",
  BonnetHood: "Bonnet",
  CockpitDriver: "Cockpit",
};

const TIME_PRESETS = ["dawn", "morning", "midday", "golden", "dusk", "night"];
const TIME_LABELS = {
  dawn: "Dawn",
  morning: "Morning",
  midday: "Midday",
  golden: "Golden",
  dusk: "Dusk",
  night: "Night",
};

let activeRadarHandle = null;

function formatPackLabel(packId) {
  if (!packId || typeof packId !== "string") return "Free Roam";
  if (PACK_LABELS[packId]) return PACK_LABELS[packId];
  return packId
    .split("-")
    .filter(Boolean)
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
    .join(" ");
}

function formatDistance(meters) {
  if (!Number.isFinite(meters) || meters < 0) return "";
  if (meters >= 1000) return `${(meters / 1000).toFixed(1)} km`;
  return `${Math.round(meters)} m`;
}

function normalizeSurface(surface) {
  if (typeof surface !== "string") return "bitumen";
  const s = surface.trim().toLowerCase().replace(/\s+/g, "_");
  if (s === "creek" || s === "creek_bank" || s === "creekbank") return "creek_bank";
  if (s in SURFACE_LABELS) return s;
  if (s.includes("gravel")) return "gravel";
  if (s.includes("grass")) return "grass";
  if (s.includes("silt") || s.includes("sand") || s.includes("mud")) return "silt";
  return "bitumen";
}

function wrapAngle(rad) {
  let a = rad;
  while (a > Math.PI) a -= Math.PI * 2;
  while (a < -Math.PI) a += Math.PI * 2;
  return a;
}

function lerpAngle(current, target, alpha) {
  return wrapAngle(current + wrapAngle(target - current) * alpha);
}

function readVehicleState() {
  if (typeof window === "undefined") return null;
  const v = window.__webizenVehicleState;
  if (!v || typeof v !== "object") return null;

  const x = Number.isFinite(v.x) ? v.x : 0;
  const z = Number.isFinite(v.z) ? v.z : 0;
  const y = Number.isFinite(v.y) ? v.y : 0;
  const headingRad = Number.isFinite(v.heading_rad)
    ? v.heading_rad
    : Number.isFinite(v.yaw_rad)
      ? v.yaw_rad
      : 0;
  const speedKmh = Number.isFinite(v.speed_kmh) ? v.speed_kmh : 0;
  const driving = typeof v.driving === "boolean" ? v.driving : Boolean(v.active);
  const hitched = typeof v.hitched === "boolean" ? v.hitched : Boolean(v.hitch_attached);
  const trailerPresent =
    typeof v.trailer_present === "boolean" ? v.trailer_present : hitched;
  const articulationDeg = Number.isFinite(v.articulation_deg)
    ? v.articulation_deg
    : Number.isFinite(v.trailer_yaw_deg)
      ? wrapAngle((v.trailer_yaw_deg * Math.PI) / 180 - headingRad) * (180 / Math.PI)
      : 0;

  return {
    x,
    z,
    y,
    heading_rad: headingRad,
    speed_kmh: speedKmh,
    gear: typeof v.gear === "string" && v.gear ? v.gear : driving ? "D1" : "P",
    surface: normalizeSurface(v.surface),
    driving,
    hitched,
    headlights: Boolean(v.headlights),
    camera_mode: typeof v.camera_mode === "string" ? v.camera_mode : "ChaseFollow",
    rig_id: typeof v.rig_id === "string" ? v.rig_id : "passat-b7-jayco",
    rig_class: typeof v.rig_class === "string" ? v.rig_class : "car-camper-trailer",
    trailer_present: trailerPresent,
    trailer_x: Number.isFinite(v.trailer_x) ? v.trailer_x : null,
    trailer_z: Number.isFinite(v.trailer_z) ? v.trailer_z : null,
    trailer_heading_rad: Number.isFinite(v.trailer_heading_rad)
      ? v.trailer_heading_rad
      : null,
    articulation_deg: articulationDeg,
    jackknife_warning:
      Boolean(v.jackknife_warning) || (hitched && Math.abs(articulationDeg) > 55),
    rear_mirror_occluded: Boolean(v.rear_mirror_occluded),
    grade_percent: Number.isFinite(v.grade_percent) ? v.grade_percent : 0,
    coolant_temp_c: Number.isFinite(v.coolant_temp_c) ? v.coolant_temp_c : 88,
    oil_temp_c: Number.isFinite(v.oil_temp_c) ? v.oil_temp_c : 94,
    thermal_warning: Boolean(v.thermal_warning),
    camp_deployed: Boolean(v.camp_deployed),
    solar_watts: Number.isFinite(v.solar_watts) ? v.solar_watts : 0,
    battery_pct: Number.isFinite(v.battery_pct) ? v.battery_pct : 100,
    water_pct: Number.isFinite(v.water_pct) ? v.water_pct : 100,
    active_tile_id: typeof v.active_tile_id === "string" ? v.active_tile_id : null,
  };
}

function loadSharedWorldTiles(url = WORLD_TILES_URL) {
  if (typeof window === "undefined" || typeof fetch !== "function") {
    return Promise.resolve(null);
  }
  if (window.__webizenWorldTilesData) {
    return Promise.resolve(window.__webizenWorldTilesData);
  }
  if (!window.__webizenWorldTilesPromise) {
    window.__webizenWorldTilesPromise = fetch(url, { cache: "no-cache" })
      .then((res) => {
        if (!res.ok) throw new Error(`Failed to fetch ${url} (${res.status})`);
        return res.json();
      })
      .then((data) => {
        window.__webizenWorldTilesData = data;
        return data;
      })
      .catch(() => null);
  }
  return window.__webizenWorldTilesPromise;
}

function flattenWorldIndex(data) {
  const roads = [];
  const spawns = Array.isArray(data?.spawns) ? data.spawns : [];
  if (Array.isArray(data?.tiles)) {
    for (const tile of data.tiles) {
      for (const road of tile?.roads || []) {
        if (Array.isArray(road?.points_enu_m) && road.points_enu_m.length >= 2) {
          let minX = Infinity,
            maxX = -Infinity,
            minZ = Infinity,
            maxZ = -Infinity;
          for (const pt of road.points_enu_m) {
            if (pt[0] < minX) minX = pt[0];
            if (pt[0] > maxX) maxX = pt[0];
            if (pt[1] < minZ) minZ = pt[1];
            if (pt[1] > maxZ) maxZ = pt[1];
          }
          roads.push({ ...road, _bounds: [minX, minZ, maxX, maxZ] });
        }
      }
    }
  }
  return { roads, spawns };
}

function emitBridge(name, detail) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(`webizen:${name}`, { detail }));
}

function triggerWorldKey(key) {
  if (typeof document === "undefined") return;
  document.dispatchEvent(
    new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })
  );
}

function setText(el, val) {
  if (el && el.textContent !== val) el.textContent = val;
}

function setHidden(el, hidden) {
  if (el && el.hidden !== hidden) el.hidden = hidden;
}

function setAttr(el, name, val) {
  if (el && el.getAttribute(name) !== val) el.setAttribute(name, val);
}

function createHudMarkup() {
  const root = document.createElement("aside");
  root.id = "webizen-hud-radar-root";
  root.setAttribute("aria-label", "Driving, towing, camp and minimap HUD");

  root.innerHTML = `
    <div class="whud-mini-bar">
      <span class="whud-mini-speed" data-role="mini-speed">0 km/h</span>
      <span class="whud-mini-meta" data-role="mini-meta">P · Bitumen</span>
      <button type="button" class="whud-pill-btn whud-min-btn" data-action="expand" aria-label="Expand driving radar HUD" aria-expanded="false">Expand</button>
    </div>

    <div class="whud-topbar">
      <button type="button" class="whud-pill-btn whud-pack-badge" data-action="pack" title="Switch Semantic World Pack (P)">
        <span class="whud-pack-name" data-role="pack-name">Free Roam</span>
        <span class="whud-kbd">P</span>
      </button>
      <button type="button" class="whud-pill-btn whud-lights-btn" data-action="lights" aria-pressed="false" title="Toggle Headlights (L)">
        <span data-role="lights-label">Lights Off</span>
        <span class="whud-kbd">L</span>
      </button>
      <button type="button" class="whud-pill-btn" data-action="time" title="Cycle Time of Day (T)">
        <span data-role="time-label">Morning</span>
        <span class="whud-kbd">T</span>
      </button>
      <button type="button" class="whud-pill-btn whud-min-btn" data-action="minimize" aria-label="Minimize driving radar HUD" aria-expanded="true" title="Minimize HUD">
        −
      </button>
    </div>

    <div class="whud-main">
      <div class="whud-radar-frame">
        <button type="button" class="whud-radar-btn" data-action="open-map" aria-label="Open Fullscreen World Map (M)">
          <canvas class="whud-radar-canvas" aria-hidden="true"></canvas>
        </button>
        <span class="whud-radar-overlay-tl" data-role="gps-dist"></span>
        <span class="whud-radar-overlay-tr" data-role="radar-orient">N↑</span>
        <span class="whud-radar-overlay-bl" data-role="radar-scale">150 m</span>
      </div>

      <div class="whud-telemetry">
        <div class="whud-speed-row">
          <div class="whud-speed-group">
            <span class="whud-speed-val" data-role="speed">0</span>
            <span class="whud-speed-unit">km/h</span>
          </div>
          <span class="whud-gear-badge" data-role="gear" aria-label="Gear">P</span>
        </div>

        <div class="whud-chips-row">
          <span class="whud-surface-badge" data-role="surface-badge" data-surface="bitumen">
            <span class="whud-surface-dot" aria-hidden="true"></span>
            <span data-role="surface-label">Bitumen</span>
          </span>
          <button type="button" class="whud-pill-btn whud-cam-btn" data-action="camera" title="Cycle Camera Mode (C)">
            <span data-role="cam-label">Chase</span>
          </button>
        </div>

        <div class="whud-tow-card" data-role="tow-card" data-hitched="false" hidden>
          <div class="whud-tow-head">
            <span class="whud-hitch-state" data-role="hitch-state">Unhitched</span>
            <span class="whud-art-angle" data-role="art-angle">0°</span>
          </div>
          <div class="whud-arc-wrap">
            <svg class="whud-arc-svg" viewBox="0 0 60 28" aria-hidden="true">
              <path d="M 6 24 A 24 24 0 0 1 54 24" fill="none" stroke="rgba(213,216,181,0.2)" stroke-width="4" stroke-linecap="round"/>
              <path d="M 6 24 A 24 24 0 0 1 13 10" fill="none" stroke="rgba(255,155,133,0.55)" stroke-width="4" stroke-linecap="round"/>
              <path d="M 47 10 A 24 24 0 0 1 54 24" fill="none" stroke="rgba(255,155,133,0.55)" stroke-width="4" stroke-linecap="round"/>
              <line data-role="art-needle" x1="30" y1="24" x2="30" y2="3" stroke="#9ce6cb" stroke-width="2.5" stroke-linecap="round"/>
              <circle cx="30" cy="24" r="3" fill="#efcc8e"/>
            </svg>
            <div class="whud-tow-badges">
              <span class="whud-mini-tag is-alert" data-role="jackknife-tag" hidden>Jackknife Risk</span>
              <span class="whud-mini-tag" data-role="mirror-tag" hidden>Rear Mirror Occluded</span>
            </div>
          </div>
        </div>

        <div class="whud-thermal-badge" data-role="thermal-badge" hidden>
          <span data-role="grade-label">+0%</span>
          <span data-role="temp-label">90°C / 96°C</span>
        </div>
      </div>
    </div>

    <div class="whud-camp-card" data-role="camp-card" hidden>
      <div class="whud-camp-banner">
        <span>Camp Deployed — Press K to pack before driving</span>
      </div>
      <div class="whud-camp-metrics">
        <div class="whud-camp-stat">
          <span>Solar</span>
          <strong data-role="solar-val">0 W</strong>
        </div>
        <div class="whud-camp-stat">
          <span>Battery</span>
          <strong data-role="battery-val">100%</strong>
          <div class="whud-meter"><i data-role="battery-bar" style="width:100%"></i></div>
        </div>
        <div class="whud-camp-stat">
          <span>Water</span>
          <strong data-role="water-val">100%</strong>
          <div class="whud-meter"><i data-role="water-bar" style="width:100%"></i></div>
        </div>
      </div>
    </div>

    <div class="whud-activity-bar" data-role="activity-bar" hidden></div>

    <div class="whud-keybinds" aria-label="Contextual controls">
      <button type="button" class="whud-keybind-btn" data-keybind="F" aria-pressed="false"><span class="whud-kbd">F</span><span>Drive</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="H" aria-pressed="false"><span class="whud-kbd">H</span><span>Hitch</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="K" aria-pressed="false"><span class="whud-kbd">K</span><span>Camp</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="C"><span class="whud-kbd">C</span><span>Cam</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="M"><span class="whud-kbd">M</span><span>Map</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="P"><span class="whud-kbd">P</span><span>Packs</span></button>
      <button type="button" class="whud-keybind-btn" data-keybind="J"><span class="whud-kbd">J</span><span>Journal</span></button>
    </div>
  `;
  return root;
}

export function initOpenWorldRadar(options = {}) {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return null;
  }
  if (activeRadarHandle) {
    return activeRadarHandle;
  }

  const existingRoot = document.getElementById("webizen-hud-radar-root");
  const root = existingRoot || createHudMarkup();
  if (!existingRoot) {
    (options.mount || document.body).appendChild(root);
  }

  const q = (role) => root.querySelector(`[data-role="${role}"]`);
  const els = {
    miniSpeed: q("mini-speed"),
    miniMeta: q("mini-meta"),
    packName: q("pack-name"),
    lightsBtn: root.querySelector('[data-action="lights"]'),
    lightsLabel: q("lights-label"),
    timeLabel: q("time-label"),
    canvas: root.querySelector(".whud-radar-canvas"),
    gpsDist: q("gps-dist"),
    radarOrient: q("radar-orient"),
    radarScale: q("radar-scale"),
    speed: q("speed"),
    gear: q("gear"),
    surfaceBadge: q("surface-badge"),
    surfaceLabel: q("surface-label"),
    camLabel: q("cam-label"),
    towCard: q("tow-card"),
    hitchState: q("hitch-state"),
    artAngle: q("art-angle"),
    artNeedle: q("art-needle"),
    jackknifeTag: q("jackknife-tag"),
    mirrorTag: q("mirror-tag"),
    thermalBadge: q("thermal-badge"),
    gradeLabel: q("grade-label"),
    tempLabel: q("temp-label"),
    campCard: q("camp-card"),
    solarVal: q("solar-val"),
    batteryVal: q("battery-val"),
    batteryBar: q("battery-bar"),
    waterVal: q("water-val"),
    waterBar: q("water-bar"),
    activityBar: q("activity-bar"),
    kbDrive: root.querySelector('[data-keybind="F"]'),
    kbHitch: root.querySelector('[data-keybind="H"]'),
    kbCamp: root.querySelector('[data-keybind="K"]'),
  };

  let worldIndex = { roads: [], spawns: [] };
  let activeWaypoint = null;
  let activePackId = "free-roam";
  let timePreset = "morning";
  let activityText = "";
  let geoPinsByLayer = new Map();
  let smoothedHeading = 0;
  let lastRenderMs = 0;
  let rafId = 0;
  let destroyed = false;

  const prefersReducedMotion = () =>
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  loadSharedWorldTiles(options.worldTilesUrl || WORLD_TILES_URL).then((data) => {
    if (data && !destroyed) {
      worldIndex = flattenWorldIndex(data);
    }
  });

  function setMinimized(minimized) {
    root.classList.toggle("is-minimized", minimized);
    const minBtn = root.querySelector('[data-action="minimize"]');
    const expBtn = root.querySelector('[data-action="expand"]');
    if (minBtn) setAttr(minBtn, "aria-expanded", String(!minimized));
    if (expBtn) setAttr(expBtn, "aria-expanded", String(!minimized));
  }

  function handleActionClick(event) {
    const actionEl = event.target.closest("[data-action], [data-keybind]");
    if (!actionEl) return;

    const action = actionEl.dataset.action;
    if (action === "minimize") {
      setMinimized(true);
      return;
    }
    if (action === "expand") {
      setMinimized(false);
      return;
    }
    if (action === "open-map") {
      emitBridge("map-toggle", { open: true });
      return;
    }
    if (action === "lights") {
      emitBridge("headlights-toggle", { source: "hud-radar" });
      return;
    }
    if (action === "time") {
      const idx = TIME_PRESETS.indexOf(timePreset);
      const next = TIME_PRESETS[(idx + 1) % TIME_PRESETS.length];
      timePreset = next;
      emitBridge("time-of-day", { preset: next });
      return;
    }
    if (action === "camera") {
      emitBridge("drive-camera-toggle", {});
      return;
    }
    if (action === "pack") {
      triggerWorldKey("p");
      return;
    }

    const kb = actionEl.dataset.keybind;
    if (!kb) return;
    if (kb === "F") emitBridge("drive-toggle", { source: "hud-radar" });
    else if (kb === "H") emitBridge("hitch-toggle", { source: "hud-radar" });
    else if (kb === "K") emitBridge("camp-deploy-toggle", {});
    else if (kb === "C") emitBridge("drive-camera-toggle", {});
    else if (kb === "M") emitBridge("map-toggle", { open: true });
    else if (kb === "P") triggerWorldKey("p");
    else if (kb === "J") emitBridge("journal-toggle", { open: true });
  }

  root.addEventListener("click", handleActionClick);

  const onWaypointSet = (e) => {
    const d = e?.detail;
    if (!d || d.clear) {
      activeWaypoint = null;
      return;
    }
    if (Array.isArray(d.enu) && d.enu.length === 2) {
      activeWaypoint = {
        id: d.id || null,
        label: d.label || "Waypoint",
        enu: d.enu,
        route_enu: Array.isArray(d.route_enu) ? d.route_enu : null,
        distance_m: Number.isFinite(d.distance_m) ? d.distance_m : null,
      };
    }
  };

  const onPackSelect = (e) => {
    const id = e?.detail?.pack_id;
    if (typeof id === "string" && id) {
      activePackId = id;
    }
  };

  const onGeoPinsUpdated = (e) => {
    const d = e?.detail;
    if (!d || typeof d.layer_id !== "string") return;
    if (Array.isArray(d.pins) && d.pins.length > 0) {
      geoPinsByLayer.set(d.layer_id, d.pins);
    } else {
      geoPinsByLayer.delete(d.layer_id);
    }
  };

  const onActivityState = (e) => {
    const d = e?.detail;
    if (!d) return;
    if (typeof d.pack_id === "string" && d.pack_id) {
      activePackId = d.pack_id;
    }
    const parts = [];
    if (d.objective) parts.push(d.objective);
    if (Number.isFinite(d.distance_m)) parts.push(formatDistance(d.distance_m));
    if (d.toast) parts.push(d.toast);
    activityText = parts.join(" · ");
  };

  const onTimeOfDay = (e) => {
    const preset = e?.detail?.preset;
    if (typeof preset === "string" && preset in TIME_LABELS) {
      timePreset = preset;
    }
  };

  const onCampToggle = (e) => {
    const reason = e?.detail?.blocked_reason;
    if (typeof reason === "string" && reason) {
      activityText = reason;
    }
  };

  window.addEventListener("webizen:waypoint-set", onWaypointSet);
  window.addEventListener("webizen:pack-select", onPackSelect);
  window.addEventListener("webizen:geo-pins-updated", onGeoPinsUpdated);
  window.addEventListener("webizen:activity-state", onActivityState);
  window.addEventListener("webizen:time-of-day", onTimeOfDay);
  window.addEventListener("webizen:camp-deploy-toggle", onCampToggle);

  function updateDomTelemetry(veh) {
    const speedAbs = Math.round(Math.abs(veh.speed_kmh));
    const surfaceLabel = SURFACE_LABELS[veh.surface] || "Bitumen";

    setText(els.speed, String(speedAbs));
    setText(els.gear, veh.gear);
    setText(els.surfaceLabel, surfaceLabel);
    setAttr(els.surfaceBadge, "data-surface", veh.surface);
    setText(els.camLabel, CAMERA_LABELS[veh.camera_mode] || veh.camera_mode);

    setText(els.miniSpeed, `${speedAbs} km/h`);
    setText(els.miniMeta, `${veh.gear} · ${surfaceLabel}`);

    setText(els.packName, formatPackLabel(activePackId));
    setAttr(els.lightsBtn, "aria-pressed", String(veh.headlights));
    setText(els.lightsLabel, veh.headlights ? "Lights On" : "Lights Off");
    setText(els.timeLabel, TIME_LABELS[timePreset] || "Morning");
    setText(els.radarOrient, veh.driving ? "HDG↑" : "N↑");

    setAttr(els.kbDrive, "aria-pressed", String(veh.driving));
    setAttr(els.kbHitch, "aria-pressed", String(veh.hitched));
    setAttr(els.kbCamp, "aria-pressed", String(veh.camp_deployed));

    // Contextual towing card
    const showTow = veh.trailer_present || veh.hitched;
    setHidden(els.towCard, !showTow);
    if (showTow) {
      setAttr(els.towCard, "data-hitched", String(veh.hitched));
      setText(els.hitchState, veh.hitched ? "Trailer Hitched" : "Trailer Unhitched");
      const artClamped = Math.max(-90, Math.min(90, veh.articulation_deg));
      const artRounded = Math.round(veh.articulation_deg);
      setText(
        els.artAngle,
        `${artRounded > 0 ? "+" : ""}${artRounded}°`
      );
      els.towCard.classList.toggle("is-jackknife", veh.jackknife_warning);
      setHidden(els.jackknifeTag, !veh.jackknife_warning);
      setHidden(els.mirrorTag, !veh.rear_mirror_occluded);

      // Update articulation SVG needle (pivot 30,24, radius 21)
      const rad = (artClamped * Math.PI) / 180;
      const nx = (30 + Math.sin(rad) * 21).toFixed(1);
      const ny = (24 - Math.cos(rad) * 21).toFixed(1);
      setAttr(els.artNeedle, "x2", nx);
      setAttr(els.artNeedle, "y2", ny);
      setAttr(
        els.artNeedle,
        "stroke",
        veh.jackknife_warning ? "#ff9b85" : "#9ce6cb"
      );
    }

    // Thermal / hill-climb badge
    const climbing = Math.abs(veh.grade_percent) >= 4;
    const warm =
      veh.thermal_warning || veh.coolant_temp_c >= 98 || veh.oil_temp_c >= 115;
    const showThermal = climbing || warm;
    setHidden(els.thermalBadge, !showThermal);
    if (showThermal) {
      els.thermalBadge.classList.toggle("is-hot", veh.thermal_warning);
      const g = Math.round(veh.grade_percent);
      setText(els.gradeLabel, `Grade ${g >= 0 ? "+" : ""}${g}%`);
      setText(
        els.tempLabel,
        `${Math.round(veh.coolant_temp_c)}°C / ${Math.round(veh.oil_temp_c)}°C`
      );
    }

    // Deployed Camp readout
    setHidden(els.campCard, !veh.camp_deployed);
    if (veh.camp_deployed) {
      setText(els.solarVal, `${Math.round(veh.solar_watts)} W`);
      const bat = Math.max(0, Math.min(100, Math.round(veh.battery_pct)));
      const wat = Math.max(0, Math.min(100, Math.round(veh.water_pct)));
      setText(els.batteryVal, `${bat}%`);
      setText(els.waterVal, `${wat}%`);
      if (els.batteryBar) els.batteryBar.style.width = `${bat}%`;
      if (els.waterBar) els.waterBar.style.width = `${wat}%`;
    }

    // Waypoint distance overlay on radar
    if (activeWaypoint) {
      const direct = Math.hypot(
        activeWaypoint.enu[0] - veh.x,
        activeWaypoint.enu[1] - veh.z
      );
      setText(
        els.gpsDist,
        `${activeWaypoint.label} · ${formatDistance(direct)}`
      );
    } else {
      setText(els.gpsDist, "");
    }

    // Activity strip
    setHidden(els.activityBar, !activityText);
    if (activityText) {
      setText(els.activityBar, activityText);
    }
  }

  function drawRadar(veh) {
    const canvas = els.canvas;
    if (!canvas || root.classList.contains("is-minimized")) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width < 10 || rect.height < 10) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const targetW = Math.round(rect.width * dpr);
    const targetH = Math.round(rect.height * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    const cx = w * 0.5;
    const cy = h * 0.56;

    // Speed-adaptive radar span (meters across half-height)
    const speedNorm = Math.min(1, Math.abs(veh.speed_kmh) / 90);
    const rangeMeters = 125 + speedNorm * 145;
    const pxPerMeter = (Math.min(w, h) * 0.45) / rangeMeters;
    setText(els.radarScale, `${Math.round(rangeMeters)} m`);

    // Heading-up when driving, North-up on foot
    const targetRot = veh.driving ? veh.heading_rad : 0;
    smoothedHeading = prefersReducedMotion()
      ? targetRot
      : lerpAngle(smoothedHeading, targetRot, 0.22);

    ctx.clearRect(0, 0, w, h);

    // Background & subtle range rings
    ctx.fillStyle = "#0b1e19";
    ctx.fillRect(0, 0, w, h);

    ctx.save();
    ctx.strokeStyle = "rgba(156, 230, 203, 0.12)";
    ctx.lineWidth = dpr;
    for (const frac of [0.38, 0.74, 1.1]) {
      ctx.beginPath();
      ctx.arc(cx, cy, rangeMeters * frac * pxPerMeter, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.restore();

    // World-space rotated layer centered on vehicle (veh.x, veh.z)
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(smoothedHeading);

    const cullM = rangeMeters * 2.2;
    const vx = veh.x;
    const vz = veh.z;

    // 1. Roads
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    for (const road of worldIndex.roads) {
      const [minX, minZ, maxX, maxZ] = road._bounds;
      if (
        maxX < vx - cullM ||
        minX > vx + cullM ||
        maxZ < vz - cullM ||
        minZ > vz + cullM
      ) {
        continue;
      }
      const pts = road.points_enu_m;
      const halfW = (road.half_width_m || 3) * 2 * pxPerMeter;

      ctx.beginPath();
      for (let i = 0; i < pts.length; i++) {
        const px = (pts[i][0] - vx) * pxPerMeter;
        const py = (pts[i][1] - vz) * pxPerMeter;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }

      // Dark casing
      ctx.setLineDash([]);
      ctx.strokeStyle = "rgba(5, 13, 11, 0.85)";
      ctx.lineWidth = Math.max(4 * dpr, halfW + 2.5 * dpr);
      ctx.stroke();

      // Surface fill
      if (road.caravan_suitable === false) {
        ctx.setLineDash([5 * dpr, 4 * dpr]);
      }
      if (road.surface === "bitumen") ctx.strokeStyle = "#cbd8c6";
      else if (road.surface === "gravel") ctx.strokeStyle = "#cfa76b";
      else ctx.strokeStyle = "#76a87d";
      ctx.lineWidth = Math.max(2.2 * dpr, halfW);
      ctx.stroke();
    }
    ctx.setLineDash([]);

    // 2. Active GPS Route
    if (activeWaypoint) {
      const routePts =
        activeWaypoint.route_enu && activeWaypoint.route_enu.length >= 2
          ? activeWaypoint.route_enu
          : [
              [vx, vz],
              activeWaypoint.enu,
            ];

      ctx.beginPath();
      for (let i = 0; i < routePts.length; i++) {
        const rx = (routePts[i][0] - vx) * pxPerMeter;
        const ry = (routePts[i][1] - vz) * pxPerMeter;
        if (i === 0) ctx.moveTo(rx, ry);
        else ctx.lineTo(rx, ry);
      }
      ctx.strokeStyle = "rgba(156, 230, 203, 0.42)";
      ctx.lineWidth = 6 * dpr;
      ctx.stroke();
      ctx.strokeStyle = "#ffd484";
      ctx.lineWidth = 2.6 * dpr;
      ctx.stroke();

      // Target beacon
      const wx = (activeWaypoint.enu[0] - vx) * pxPerMeter;
      const wy = (activeWaypoint.enu[1] - vz) * pxPerMeter;
      ctx.beginPath();
      ctx.arc(wx, wy, 5.5 * dpr, 0, Math.PI * 2);
      ctx.fillStyle = "#ffd484";
      ctx.fill();
      ctx.strokeStyle = "#071411";
      ctx.lineWidth = 1.8 * dpr;
      ctx.stroke();
    }

    // 3. Spawns & Camp Bays
    for (const sp of worldIndex.spawns) {
      const pos = sp.position_enu_m;
      if (!Array.isArray(pos)) continue;
      const dx = pos[0] - vx;
      const dz = pos[1] - vz;
      if (Math.abs(dx) > cullM || Math.abs(dz) > cullM) continue;

      const sx = dx * pxPerMeter;
      const sy = dz * pxPerMeter;
      ctx.save();
      ctx.translate(sx, sy);
      ctx.rotate(-smoothedHeading); // Keep marker upright

      if (sp.is_camp_bay) {
        // Tent triangle icon
        ctx.beginPath();
        ctx.moveTo(0, -5.5 * dpr);
        ctx.lineTo(5 * dpr, 4 * dpr);
        ctx.lineTo(-5 * dpr, 4 * dpr);
        ctx.closePath();
        ctx.fillStyle = "#9ce6cb";
        ctx.fill();
        ctx.strokeStyle = "#081713";
        ctx.lineWidth = 1.4 * dpr;
        ctx.stroke();
      } else {
        // Diamond POI
        ctx.beginPath();
        ctx.moveTo(0, -4.5 * dpr);
        ctx.lineTo(4.5 * dpr, 0);
        ctx.lineTo(0, 4.5 * dpr);
        ctx.lineTo(-4.5 * dpr, 0);
        ctx.closePath();
        ctx.fillStyle = "#efcc8e";
        ctx.fill();
        ctx.strokeStyle = "#081713";
        ctx.lineWidth = 1.3 * dpr;
        ctx.stroke();
      }
      ctx.restore();
    }

    // 4. Published Geo-Layer Pins
    for (const pins of geoPinsByLayer.values()) {
      for (const pin of pins) {
        if (!Array.isArray(pin?.enu)) continue;
        const dx = pin.enu[0] - vx;
        const dz = pin.enu[1] - vz;
        if (Math.abs(dx) > cullM || Math.abs(dz) > cullM) continue;
        ctx.beginPath();
        ctx.arc(dx * pxPerMeter, dz * pxPerMeter, 3.5 * dpr, 0, Math.PI * 2);
        ctx.fillStyle = "#8ad6ea";
        ctx.fill();
        ctx.strokeStyle = "#081713";
        ctx.lineWidth = 1.2 * dpr;
        ctx.stroke();
      }
    }

    // 5. Trailer icon (when hitched or trailer_present with coordinates)
    if (veh.hitched || (veh.trailer_present && veh.trailer_x !== null)) {
      let tx = 0;
      let tz = 0;
      let tRot = 0;
      if (veh.trailer_x !== null && veh.trailer_z !== null) {
        tx = (veh.trailer_x - vx) * pxPerMeter;
        tz = (veh.trailer_z - vz) * pxPerMeter;
        tRot = -(veh.trailer_heading_rad ?? veh.heading_rad);
      } else {
        const trHeading =
          veh.heading_rad + (veh.articulation_deg * Math.PI) / 180;
        const fx = -Math.sin(trHeading);
        const fz = -Math.cos(trHeading);
        const hitchBack = Math.max(7 * dpr, 5.2 * pxPerMeter);
        tx = -fx * hitchBack;
        tz = -fz * hitchBack;
        tRot = -trHeading;
      }

      // Drawbar
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(tx, tz);
      ctx.strokeStyle = veh.jackknife_warning ? "#ff9b85" : "#d5d8b5";
      ctx.lineWidth = 1.6 * dpr;
      ctx.stroke();

      // Trailer body
      ctx.save();
      ctx.translate(tx, tz);
      ctx.rotate(tRot);
      const tw = 5.5 * dpr;
      const tl = 9.5 * dpr;
      ctx.fillStyle = veh.jackknife_warning ? "#e05a47" : "#f5eedb";
      ctx.strokeStyle = "#081713";
      ctx.lineWidth = 1.4 * dpr;
      ctx.fillRect(-tw * 0.5, -tl * 0.5, tw, tl);
      ctx.strokeRect(-tw * 0.5, -tl * 0.5, tw, tl);
      ctx.restore();
    }

    // 6. Vehicle player arrow
    ctx.save();
    ctx.rotate(-veh.heading_rad);
    ctx.beginPath();
    ctx.moveTo(0, -8 * dpr);
    ctx.lineTo(5.6 * dpr, 6.2 * dpr);
    ctx.lineTo(0, 3.2 * dpr);
    ctx.lineTo(-5.6 * dpr, 6.2 * dpr);
    ctx.closePath();
    ctx.fillStyle = veh.camp_deployed ? "#9ce6cb" : "#ffd484";
    ctx.fill();
    ctx.strokeStyle = "#071411";
    ctx.lineWidth = 1.6 * dpr;
    ctx.stroke();
    ctx.restore();

    ctx.restore(); // End rotated world transform

    // 7. Off-radar waypoint directional edge arrow
    if (activeWaypoint) {
      const dx = activeWaypoint.enu[0] - vx;
      const dz = activeWaypoint.enu[1] - vz;
      const cosR = Math.cos(smoothedHeading);
      const sinR = Math.sin(smoothedHeading);
      const rx = (dx * cosR - dz * sinR) * pxPerMeter;
      const ry = (dx * sinR + dz * cosR) * pxPerMeter;
      const distPx = Math.hypot(rx, ry);
      const edgeR = Math.min(w, h) * 0.42;
      if (distPx > edgeR) {
        const ang = Math.atan2(ry, rx);
        const ex = cx + Math.cos(ang) * edgeR;
        const ey = cy + Math.sin(ang) * edgeR;
        ctx.save();
        ctx.translate(ex, ey);
        ctx.rotate(ang + Math.PI * 0.5);
        ctx.beginPath();
        ctx.moveTo(0, -5 * dpr);
        ctx.lineTo(4 * dpr, 4 * dpr);
        ctx.lineTo(-4 * dpr, 4 * dpr);
        ctx.closePath();
        ctx.fillStyle = "#ffd484";
        ctx.fill();
        ctx.restore();
      }
    }

    // 8. North rim indicator
    const northAng = smoothedHeading - Math.PI * 0.5;
    const rimR = Math.min(w, h) * 0.43;
    const nx = cx + Math.cos(northAng) * rimR;
    const ny = cy + Math.sin(northAng) * rimR;
    ctx.save();
    ctx.fillStyle = "rgba(8, 22, 18, 0.85)";
    ctx.beginPath();
    ctx.arc(nx, ny, 7 * dpr, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = "#efcc8e";
    ctx.font = `700 ${Math.round(8.5 * dpr)}px system-ui, sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("N", nx, ny + 0.5 * dpr);
    ctx.restore();
  }

  function frame(now) {
    if (destroyed) return;
    rafId = window.requestAnimationFrame(frame);
    const veh = readVehicleState() || {
      x: 0,
      z: 0,
      y: 0,
      heading_rad: 0,
      speed_kmh: 0,
      gear: "P",
      surface: "bitumen",
      driving: false,
      hitched: false,
      headlights: false,
      camera_mode: "ChaseFollow",
      trailer_present: false,
      trailer_x: null,
      trailer_z: null,
      trailer_heading_rad: null,
      articulation_deg: 0,
      jackknife_warning: false,
      rear_mirror_occluded: false,
      grade_percent: 0,
      coolant_temp_c: 88,
      oil_temp_c: 94,
      thermal_warning: false,
      camp_deployed: false,
      solar_watts: 0,
      battery_pct: 100,
      water_pct: 100,
    };

    // 30-60fps when driving/moving, ~12fps when parked/idle
    const minInterval = veh.driving || Math.abs(veh.speed_kmh) > 0.2 ? 16 : 80;
    if (now - lastRenderMs < minInterval) return;
    lastRenderMs = now;

    updateDomTelemetry(veh);
    drawRadar(veh);
  }

  rafId = window.requestAnimationFrame(frame);

  activeRadarHandle = {
    root,
    setMinimized,
    destroy() {
      destroyed = true;
      window.cancelAnimationFrame(rafId);
      root.removeEventListener("click", handleActionClick);
      window.removeEventListener("webizen:waypoint-set", onWaypointSet);
      window.removeEventListener("webizen:pack-select", onPackSelect);
      window.removeEventListener("webizen:geo-pins-updated", onGeoPinsUpdated);
      window.removeEventListener("webizen:activity-state", onActivityState);
      window.removeEventListener("webizen:time-of-day", onTimeOfDay);
      window.removeEventListener("webizen:camp-deploy-toggle", onCampToggle);
      if (!existingRoot && root.parentNode) root.parentNode.removeChild(root);
      activeRadarHandle = null;
    },
  };

  return activeRadarHandle;
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initOpenWorldRadar(), {
      once: true,
    });
  } else {
    initOpenWorldRadar();
  }
}
