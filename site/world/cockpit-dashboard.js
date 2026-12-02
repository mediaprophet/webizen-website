/*
 * Webizen Open-World — In-Car Cockpit Dashboard, Rotating Steering Wheel & Live Camper Mirrors
 * Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
 */

let mounted = false;

const CAMERA_MODES = [
  { id: "ChaseFollow", label: "Behind Car" },
  { id: "WideTowChase", label: "Wide Tow" },
  { id: "CockpitDriver", label: "In-Car Dash" },
  { id: "BonnetHood", label: "Bonnet" },
];

function getVehicleState() {
  const v = typeof window !== "undefined" ? window.__webizenVehicleState : null;
  if (!v || typeof v !== "object") {
    return {
      speed_kmh: 0,
      gear: "P",
      steer_deg: 0,
      camera_mode: "ChaseFollow",
      hitched: true,
      trailer_present: true,
      articulation_deg: 0,
      rear_mirror_occluded: false,
      rig_class: "car-camper-trailer",
      rig_id: "passat-b7-jayco",
      headlights: false,
      camp_deployed: false,
      coolant_temp_c: 88,
      oil_temp_c: 93,
      solar_watts: 0,
      battery_pct: 92,
      water_pct: 84,
      surface: "bitumen",
      driving: false,
    };
  }
  return v;
}

function getSkyPalette() {
  const preset = window.__webizenTimeOfDayState?.preset || "morning";
  switch (preset) {
    case "dawn":
      return { skyTop: "#334366", skyBot: "#df9d72", ground: "#3f4b32", road: "#494d4d" };
    case "golden":
      return { skyTop: "#365f8a", skyBot: "#ebb56c", ground: "#4f6236", road: "#535654" };
    case "dusk":
      return { skyTop: "#1a2542", skyBot: "#805568", ground: "#283322", road: "#35393a" };
    case "night":
      return { skyTop: "#090f1d", skyBot: "#152339", ground: "#131b12", road: "#202426" };
    default:
      return { skyTop: "#4d789f", skyBot: "#a5c3d6", ground: "#566f3e", road: "#555a58" };
  }
}

function drawRearOrSideMirror(canvas, state, side) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  const pal = getSkyPalette();
  const horizonY = h * 0.44;

  // Sky gradient
  const sky = ctx.createLinearGradient(0, 0, 0, horizonY);
  sky.addColorStop(0, pal.skyTop);
  sky.addColorStop(1, pal.skyBot);
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, w, horizonY);

  // Ground gradient
  const gnd = ctx.createLinearGradient(0, horizonY, 0, h);
  gnd.addColorStop(0, pal.ground);
  gnd.addColorStop(1, "#2a3820");
  ctx.fillStyle = gnd;
  ctx.fillRect(0, horizonY, w, h - horizonY);

  // Distant eucalyptus silhouette hills
  ctx.fillStyle = "rgba(35, 55, 34, 0.72)";
  ctx.beginPath();
  ctx.moveTo(0, horizonY);
  for (let i = 0; i <= 8; i++) {
    const x = (i / 8) * w;
    const hill = Math.sin(i * 1.3 + (state.x || 0) * 0.015) * 6 + 6;
    ctx.lineTo(x, horizonY - hill);
  }
  ctx.lineTo(w, horizonY);
  ctx.closePath();
  ctx.fill();

  // Perspective road receding behind the vehicle
  const artDeg = Number(state.articulation_deg || 0);
  const steerShift = Number(state.steer_deg || 0) * 0.45;
  const vanishX =
    side === "center"
      ? w * 0.5 - steerShift
      : side === "left"
        ? w * 0.34 - steerShift * 0.5
        : w * 0.66 - steerShift * 0.5;

  ctx.fillStyle = pal.road;
  ctx.beginPath();
  ctx.moveTo(vanishX - w * 0.07, horizonY);
  ctx.lineTo(vanishX + w * 0.07, horizonY);
  ctx.lineTo(vanishX + w * 0.56, h);
  ctx.lineTo(vanishX - w * 0.56, h);
  ctx.closePath();
  ctx.fill();

  // Road dashed centerline
  ctx.strokeStyle = "rgba(236, 224, 178, 0.75)";
  ctx.lineWidth = 2;
  ctx.setLineDash([6, 6]);
  ctx.beginPath();
  ctx.moveTo(vanishX, horizonY + 2);
  ctx.lineTo(vanishX, h);
  ctx.stroke();
  ctx.setLineDash([]);

  // Render our vehicle flank in left/right side mirrors
  if (side === "left") {
    ctx.fillStyle = "#b5964f"; // Gold Passat body flank
    ctx.fillRect(w * 0.78, h * 0.44, w * 0.22, h * 0.56);
    ctx.fillStyle = "#2b373a";
    ctx.fillRect(w * 0.82, h * 0.26, w * 0.18, h * 0.20);
  } else if (side === "right") {
    ctx.fillStyle = "#b5964f";
    ctx.fillRect(0, h * 0.44, w * 0.22, h * 0.56);
    ctx.fillStyle = "#2b373a";
    ctx.fillRect(0, h * 0.26, w * 0.18, h * 0.20);
  }

  // Render the camper-trailer or caravan behind the car!
  const hasTrailer = Boolean(state.trailer_present);
  const hitched = Boolean(state.hitched ?? state.hitch_attached);
  const isCaravan = state.rig_class === "4wd-caravan" || Boolean(state.rear_mirror_occluded);

  if (hasTrailer) {
    // Camper swings visibly across rear-view & side mirrors with articulation_deg
    const swingPx = Math.max(-w * 0.34, Math.min(w * 0.34, artDeg * 1.8));
    if (side === "center") {
      const cx = w * 0.5 + swingPx;
      const boxW = isCaravan ? w * 0.72 : w * 0.52;
      const boxH = isCaravan ? h * 0.74 : state.camp_deployed ? h * 0.62 : h * 0.34;
      const topY = isCaravan ? h * 0.14 : h * 0.86 - boxH;

      // Drawbar / hitch coupling visible at bottom
      if (hitched) {
        ctx.strokeStyle = "#222726";
        ctx.lineWidth = 4;
        ctx.beginPath();
        ctx.moveTo(w * 0.5, h);
        ctx.lineTo(cx, topY + boxH);
        ctx.stroke();
      }

      // Trailer body (vintage white enamel + teal/gold Jayco stripe)
      ctx.fillStyle = "#ebe6d8";
      ctx.fillRect(cx - boxW / 2, topY, boxW, boxH);
      ctx.strokeStyle = "#303a36";
      ctx.lineWidth = 2;
      ctx.strokeRect(cx - boxW / 2, topY, boxW, boxH);

      // Classic Jayco ochre/olive waist stripe
      ctx.fillStyle = isCaravan ? "#2e5e50" : "#c6923a";
      ctx.fillRect(cx - boxW / 2 + 2, topY + boxH * 0.54, boxW - 4, Math.max(4, boxH * 0.12));
      ctx.fillStyle = "#3a5c44";
      ctx.fillRect(cx - boxW / 2 + 2, topY + boxH * 0.68, boxW - 4, Math.max(2, boxH * 0.06));

      // Front gas bottle & storage boot silhouette
      ctx.fillStyle = "#5c6763";
      ctx.fillRect(cx - boxW * 0.16, topY + boxH - 12, boxW * 0.32, 12);

      // Marker clearance lights
      ctx.fillStyle = state.headlights ? "#ffe07d" : "#b89c52";
      ctx.fillRect(cx - boxW / 2 + 4, topY + 4, 6, 4);
      ctx.fillRect(cx + boxW / 2 - 10, topY + 4, 6, 4);

      if (isCaravan) {
        ctx.fillStyle = "rgba(10, 20, 18, 0.72)";
        ctx.fillRect(cx - 56, topY + boxH * 0.24, 112, 16);
        ctx.fillStyle = "#f2d694";
        ctx.font = "bold 9px system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText("CARAVAN IN TOW", cx, topY + boxH * 0.24 + 11);
      }
    } else {
      // Side towing mirrors show the flank & corner of the camper/caravan + road edge
      const sideBias = side === "left" ? w * 0.56 : w * 0.44;
      const cx = sideBias + swingPx * 0.65;
      const boxW = isCaravan ? w * 0.36 : w * 0.30;
      const boxH = isCaravan ? h * 0.58 : h * 0.34;
      const topY = h * 0.84 - boxH;
      ctx.fillStyle = "#eae5d6";
      ctx.fillRect(cx - boxW / 2, topY, boxW, boxH);
      ctx.strokeStyle = "#2d3834";
      ctx.lineWidth = 1.5;
      ctx.strokeRect(cx - boxW / 2, topY, boxW, boxH);
      ctx.fillStyle = "#c6923a";
      ctx.fillRect(cx - boxW / 2 + 1, topY + boxH * 0.58, boxW - 2, 4);
      // Trailer wheel arch visible in side mirror
      ctx.fillStyle = "#1a1f1d";
      ctx.beginPath();
      ctx.arc(cx, topY + boxH, 7, Math.PI, 0);
      ctx.fill();
    }
  }

  // Subtle mirror glass sheen
  const sheen = ctx.createLinearGradient(0, 0, w, h);
  sheen.addColorStop(0, "rgba(255, 255, 255, 0.10)");
  sheen.addColorStop(0.5, "rgba(255, 255, 255, 0.0)");
  sheen.addColorStop(1, "rgba(0, 0, 0, 0.14)");
  ctx.fillStyle = sheen;
  ctx.fillRect(0, 0, w, h);
}

function drawBinnacle(canvas, state) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  const speed = Math.max(0, Math.min(140, Math.abs(Number(state.speed_kmh || 0))));
  const rpmNorm = Math.min(1, 0.14 + (speed % 24) / 28 + speed / 160);
  const coolant = Number(state.coolant_temp_c || 88);

  function drawDial(cx, cy, r, frac, label, valText, accent) {
    ctx.save();
    ctx.beginPath();
    ctx.arc(cx, cy, r, Math.PI * 0.78, Math.PI * 2.22);
    ctx.strokeStyle = "rgba(180, 198, 185, 0.22)";
    ctx.lineWidth = 6;
    ctx.stroke();

    const startA = Math.PI * 0.78;
    const sweep = Math.PI * 1.44;
    ctx.beginPath();
    ctx.arc(cx, cy, r, startA, startA + sweep * Math.max(0, Math.min(1, frac)));
    ctx.strokeStyle = accent;
    ctx.lineWidth = 6;
    ctx.stroke();

    // Needle
    const angle = startA + sweep * Math.max(0, Math.min(1, frac));
    ctx.strokeStyle = "#ff825c";
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(cx + Math.cos(angle) * (r - 6), cy + Math.sin(angle) * (r - 6));
    ctx.stroke();

    ctx.fillStyle = "#f2edda";
    ctx.font = "bold 15px ui-monospace, Consolas, monospace";
    ctx.textAlign = "center";
    ctx.fillText(valText, cx, cy + 6);
    ctx.fillStyle = "#96ada0";
    ctx.font = "9px system-ui, sans-serif";
    ctx.fillText(label, cx, cy + 20);
    ctx.restore();
  }

  // Left dial: Tachometer / RPM, Right dial: Speedometer km/h
  drawDial(66, 70, 44, rpmNorm, "RPM x1000", (rpmNorm * 6).toFixed(1), "#76c9a5");
  drawDial(214, 70, 44, speed / 120, "KM/H", String(Math.round(speed)), "#efcc8e");

  // Center Multi-Function Display (Gear + Coolant + Telltales)
  ctx.fillStyle = "#0e1d19";
  ctx.fillRect(117, 26, 46, 74);
  ctx.strokeStyle = "rgba(213, 216, 181, 0.25)";
  ctx.strokeRect(117, 26, 46, 74);

  ctx.fillStyle = "#ffd484";
  ctx.font = "bold 20px ui-monospace, Consolas, monospace";
  ctx.textAlign = "center";
  ctx.fillText(String(state.gear || "P"), 140, 52);

  ctx.fillStyle = state.thermal_warning ? "#ff7b63" : "#9ce6cb";
  ctx.font = "10px ui-monospace, Consolas, monospace";
  ctx.fillText(`${Math.round(coolant)}°C`, 140, 72);

  const telltales = [];
  if (state.headlights) telltales.push("HL");
  if (state.hitched ?? state.hitch_attached) telltales.push("TOW");
  if (state.camp_deployed) telltales.push("CAMP");
  ctx.fillStyle = "#d5dfcf";
  ctx.font = "bold 8.5px system-ui, sans-serif";
  ctx.fillText(telltales.join(" · ") || "READY", 140, 90);
}

export function initCockpitDashboard() {
  if (typeof window === "undefined" || typeof document === "undefined" || mounted) return null;
  mounted = true;

  // 1. Always-available quick view switcher bar (Behind Car / Wide Tow / In-Car Dash / Bonnet)
  const switcher = document.createElement("div");
  switcher.id = "webizen-view-switcher";
  switcher.setAttribute("role", "toolbar");
  switcher.setAttribute("aria-label", "Driving camera views");

  const buttons = new Map();
  for (const mode of CAMERA_MODES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = mode.label;
    btn.dataset.cameraMode = mode.id;
    btn.addEventListener("click", () => {
      window.dispatchEvent(
        new CustomEvent("webizen:drive-camera-toggle", { detail: { mode: mode.id } })
      );
    });
    switcher.appendChild(btn);
    buttons.set(mode.id, btn);
  }
  document.body.appendChild(switcher);

  // 2. Cockpit Dashboard & Live Rear/Side Mirrors Overlay (shown in CockpitDriver mode)
  const overlay = document.createElement("div");
  overlay.id = "webizen-cockpit-overlay";
  overlay.setAttribute("aria-hidden", "true");
  overlay.innerHTML = `
    <div class="wcp-roof-bar"></div>
    <div class="wcp-pillar-left"></div>
    <div class="wcp-pillar-right"></div>

    <div class="wcp-rear-mirror-wrap">
      <div class="wcp-rear-mirror-stem"></div>
      <canvas class="wcp-mirror-canvas" id="wcp-rear-mirror" width="300" height="84"></canvas>
      <div class="wcp-mirror-label">
        <span>Rear-View Mirror</span>
        <span id="wcp-rear-mirror-status">Camper in tow</span>
      </div>
    </div>

    <div class="wcp-side-mirror wcp-side-mirror-left">
      <canvas class="wcp-mirror-canvas" id="wcp-left-mirror" width="180" height="98"></canvas>
      <div class="wcp-mirror-label"><span>Left Tow Mirror</span><span id="wcp-left-ang">0°</span></div>
    </div>

    <div class="wcp-side-mirror wcp-side-mirror-right">
      <canvas class="wcp-mirror-canvas" id="wcp-right-mirror" width="180" height="98"></canvas>
      <div class="wcp-mirror-label"><span>Right Tow Mirror</span><span id="wcp-right-ang">0°</span></div>
    </div>

    <div class="wcp-dash-deck">
      <div class="wcp-center-console">
        <div class="wcp-console-title">
          <span id="wcp-rig-title">VW Passat B7 + Jayco</span>
          <span id="wcp-surface-tag">Bitumen</span>
        </div>
        <div class="wcp-console-grid">
          <div class="wcp-console-cell"><small>Hitch</small><strong id="wcp-hitch-val">Hitched</strong></div>
          <div class="wcp-console-cell"><small>Battery</small><strong id="wcp-batt-val">92%</strong></div>
          <div class="wcp-console-cell"><small>Water</small><strong id="wcp-water-val">84%</strong></div>
        </div>
      </div>

      <div class="wcp-driver-pod">
        <canvas class="wcp-binnacle-canvas" id="wcp-binnacle" width="280" height="128"></canvas>
        <svg class="wcp-wheel-svg" id="wcp-wheel" viewBox="0 0 200 200" aria-hidden="true">
          <circle cx="100" cy="100" r="82" fill="none" stroke="#1b211f" stroke-width="18" />
          <circle cx="100" cy="100" r="82" fill="none" stroke="rgba(215,190,130,0.28)" stroke-width="2" />
          <path d="M 32 104 L 82 104 L 90 128 L 110 128 L 118 104 L 168 104" fill="none" stroke="#2c3532" stroke-width="14" stroke-linecap="round" />
          <path d="M 100 116 L 100 176" stroke="#2c3532" stroke-width="16" stroke-linecap="round" />
          <circle cx="100" cy="104" r="26" fill="#171d1b" stroke="#c4a15a" stroke-width="2.5" />
          <text x="100" y="109" text-anchor="middle" fill="#e5d5a8" font-size="13" font-family="Georgia, serif" font-weight="bold">W.</text>
        </svg>
      </div>
    </div>
  `;
  document.body.appendChild(overlay);

  const rearCanvas = overlay.querySelector("#wcp-rear-mirror");
  const leftCanvas = overlay.querySelector("#wcp-left-mirror");
  const rightCanvas = overlay.querySelector("#wcp-right-mirror");
  const binnacleCanvas = overlay.querySelector("#wcp-binnacle");
  const wheelEl = overlay.querySelector("#wcp-wheel");
  const rearStatus = overlay.querySelector("#wcp-rear-mirror-status");
  const leftAng = overlay.querySelector("#wcp-left-ang");
  const rightAng = overlay.querySelector("#wcp-right-ang");
  const rigTitle = overlay.querySelector("#wcp-rig-title");
  const surfaceTag = overlay.querySelector("#wcp-surface-tag");
  const hitchVal = overlay.querySelector("#wcp-hitch-val");
  const battVal = overlay.querySelector("#wcp-batt-val");
  const waterVal = overlay.querySelector("#wcp-water-val");

  let lastDrawMs = 0;
  function frame(now) {
    const state = getVehicleState();
    const mode = state.camera_mode || "ChaseFollow";

    for (const [id, btn] of buttons) {
      btn.classList.toggle("is-active", id === mode);
    }

    const isCockpit = mode === "CockpitDriver";
    overlay.classList.toggle("is-active", isCockpit);

    if (isCockpit && now - lastDrawMs >= 33) {
      lastDrawMs = now;
      drawRearOrSideMirror(rearCanvas, state, "center");
      drawRearOrSideMirror(leftCanvas, state, "left");
      drawRearOrSideMirror(rightCanvas, state, "right");
      drawBinnacle(binnacleCanvas, state);

      const steerDeg = Number(state.steer_deg || 0);
      const wheelRot = Math.max(-420, Math.min(420, steerDeg * 10.5));
      wheelEl.style.transform = `rotate(${wheelRot.toFixed(1)}deg)`;

      const hitched = Boolean(state.hitched ?? state.hitch_attached);
      const art = Math.round(Number(state.articulation_deg || 0));
      rearStatus.textContent = state.trailer_present
        ? hitched
          ? state.rear_mirror_occluded
            ? "Caravan Occluding Rear"
            : `Camper Hitched · ${art}°`
          : "Camper Unhitched"
        : "Clear Road Behind";
      leftAng.textContent = `${art}°`;
      rightAng.textContent = `${art}°`;
      rigTitle.textContent = String(state.rig_id || "passat-b7-jayco").replaceAll("-", " ");
      surfaceTag.textContent = String(state.surface || "bitumen");
      hitchVal.textContent = state.trailer_present ? (hitched ? "Hitched" : "Unhitched") : "Solo";
      battVal.textContent = `${Math.round(Number(state.battery_pct ?? 92))}%`;
      waterVal.textContent = `${Math.round(Number(state.water_pct ?? 84))}%`;
    }

    window.requestAnimationFrame(frame);
  }
  window.requestAnimationFrame(frame);

  return { switcher, overlay };
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initCockpitDashboard(), { once: true });
  } else {
    initCockpitDashboard();
  }
}
