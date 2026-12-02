/*
 * Webizen Open-World — Playable Explorer Character Creator (Male/Female SKL1),
 * Community Grounds Establishment Guide & Bush Time-of-Day Wildlife Controller
 *
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 */

const CHAR_STORAGE_KEY = "webizen.character-profile.v1";
const CG_STORAGE_KEY = "webizen.community-grounds-progress.v1";

const DEFAULT_PROFILE = {
  sex: "male",
  name: "Alex",
  role: "Community Builder",
  heightScale: 1.0,
  fieldKit: "Field Notebook & Survey Kit",
};

const ROLES = [
  "Community Builder",
  "Field Ecologist",
  "Commons Steward",
  "Overland Traveller",
];

const KITS = [
  "Field Notebook & Survey Kit",
  "Solar & Workshop Tool Roll",
  "Binoculars & Acoustic Recorder",
  "Seedbank & Garden Trowel",
];

const TIME_PRESETS = [
  { id: "dawn", label: "Dawn", hour: "06:00", wildlife: "Kangaroos, wallabies, wombats & platypus active + dawn bird chorus" },
  { id: "morning", label: "Morning", hour: "09:15", wildlife: "Magpies, ravens, fairywrens & cockatoos active; macropods grazing near shade" },
  { id: "midday", label: "Midday", hour: "13:00", wildlife: "Bush birds active; kangaroos & wombats mostly resting out of midday heat" },
  { id: "golden", label: "Golden Hr", hour: "17:30", wildlife: "Late-afternoon golden sun — kangaroos, wallabies & wombats emerging to graze" },
  { id: "dusk", label: "Dusk", hour: "19:15", wildlife: "Evening crepuscular peak — kangaroo mobs, wombats & platypus out in force" },
  { id: "night", label: "Night", hour: "22:00", wildlife: "Birds roosted; nocturnal wombats & quiet grazing macropods" },
];

const CG_MILESTONES = [
  {
    id: "survey-bays",
    title: "1. Survey Site & Open Powered Camp Bays",
    station: "Community Grounds Turnout (330, 55)",
    detail: "Mark safe level bays with solar power & potable water bollards for $15/night early-intervention stays.",
    coords: [330, 55.1],
  },
  {
    id: "power-solar",
    title: "2. Commission Off-Grid Solar Microgrid",
    station: "Solar Battery Station (310, 62)",
    detail: "Bring the shared LiFePO4 battery bank and rooftop PV arrays online for workshop tools and bays.",
    coords: [314, 60],
  },
  {
    id: "power-workshop",
    title: "3. Power the Commons Rig Workshop",
    station: "Spotted Gum Workshop (318, 38)",
    detail: "Open shared mechanical bays so travellers and locals can service rigs, solar panels, and trailers.",
    coords: [320, 42],
  },
  {
    id: "connect-comms",
    title: "4. Reconnect Community Mesh Comms Mast",
    station: "Mesh Comms Mast (352, 28)",
    detail: "Restore local-first mesh networking and remote repair dispatch without surveillance platforms.",
    coords: [346, 33],
  },
  {
    id: "water-garden",
    title: "5. Connect Rainwater Tank & Plant Community Garden",
    station: "Rainwater Tank & Raised Beds (324, 64)",
    detail: "Plumb roof catchment to the corrugated tank and plant herbs, vegetables, and native pollinators.",
    coords: [325, 62],
  },
  {
    id: "open-gathering",
    title: "6. Open the Commons Pavilion & Gathering Circle",
    station: "Community Grounds Hall (336, 56)",
    detail: "Post the cooperative charter on the verandah noticeboard and host the first community gathering.",
    coords: [335, 55],
  },
];

function loadJson(key, fallback) {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return structuredClone(fallback);
    return { ...fallback, ...JSON.parse(raw) };
  } catch {
    return structuredClone(fallback);
  }
}

function saveJson(key, val) {
  try {
    localStorage.setItem(key, JSON.stringify(val));
  } catch {
    // ignore private-mode storage errors
  }
}

function emit(name, detail) {
  window.dispatchEvent(new CustomEvent(`webizen:${name}`, { detail }));
}

function injectStyles() {
  if (document.getElementById("webizen-char-creator-styles")) return;
  const style = document.createElement("style");
  style.id = "webizen-char-creator-styles";
  style.textContent = `
#webizen-explorer-bar {
  position: fixed;
  z-index: 18;
  left: max(14px, env(safe-area-inset-left));
  bottom: max(16px, env(safe-area-inset-bottom));
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  max-width: calc(100vw - 240px);
  font: 500 12px/1.25 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
}
#webizen-explorer-bar button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 6px 12px;
  border-radius: 999px;
  border: 1px solid rgba(213, 216, 181, 0.42);
  background: linear-gradient(175deg, rgba(12, 33, 27, 0.90), rgba(7, 21, 18, 0.95));
  color: #f4edd9;
  font: 600 12px/1.2 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  cursor: pointer;
  backdrop-filter: blur(10px);
  -webkit-backdrop-filter: blur(10px);
  box-shadow: 0 8px 22px rgba(2, 12, 9, 0.45);
}
#webizen-explorer-bar button:hover,
#webizen-explorer-bar button:focus-visible {
  border-color: #ffd484;
  outline: 2px solid rgba(156, 230, 203, 0.4);
  outline-offset: 1px;
}
#webizen-explorer-bar button.wex-accent {
  border-color: rgba(239, 204, 142, 0.62);
  color: #ffe3a6;
}
#webizen-explorer-drawer {
  position: fixed;
  z-index: 32;
  left: max(14px, env(safe-area-inset-left));
  bottom: max(62px, env(safe-area-inset-bottom));
  width: min(410px, calc(100vw - 28px));
  max-height: min(76vh, 660px);
  overflow-y: auto;
  border-radius: 16px;
  border: 1px solid rgba(213, 216, 181, 0.34);
  background: linear-gradient(180deg, rgba(11, 31, 26, 0.96), rgba(6, 19, 16, 0.98));
  color: #f4edd9;
  padding: 14px 16px 16px;
  box-shadow: 0 22px 54px rgba(2, 10, 8, 0.72);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  font: 400 13px/1.45 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
}
#webizen-explorer-drawer[hidden] { display: none !important; }
.wex-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 10px;
}
.wex-head h2 {
  margin: 0;
  font-size: 15px;
  font-weight: 700;
  color: #ffe3a6;
}
.wex-close {
  border: 1px solid rgba(213, 216, 181, 0.35);
  background: rgba(255, 255, 255, 0.06);
  color: #f4edd9;
  border-radius: 8px;
  padding: 4px 9px;
  cursor: pointer;
}
.wex-tabs {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
  margin-bottom: 12px;
}
.wex-tabs button {
  padding: 7px 8px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.25);
  background: rgba(255, 255, 255, 0.04);
  color: #d6dfd3;
  font-weight: 600;
  font-size: 12px;
  cursor: pointer;
}
.wex-tabs button[aria-selected="true"] {
  background: rgba(239, 204, 142, 0.20);
  border-color: #ffd484;
  color: #fff3d6;
}
.wex-field { margin-bottom: 10px; }
.wex-field label {
  display: block;
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: #b7c8bc;
  margin-bottom: 4px;
}
.wex-field input[type="text"],
.wex-field select {
  width: 100%;
  box-sizing: border-box;
  padding: 7px 10px;
  border-radius: 9px;
  border: 1px solid rgba(213, 216, 181, 0.32);
  background: rgba(4, 15, 12, 0.85);
  color: #f4edd9;
  font: inherit;
}
.wex-seg {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}
.wex-seg button,
.wex-actions button,
.wex-time-grid button {
  padding: 8px 10px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.28);
  background: rgba(255, 255, 255, 0.05);
  color: #edf2e6;
  font-weight: 600;
  font-size: 12px;
  cursor: pointer;
}
.wex-seg button[aria-pressed="true"],
.wex-time-grid button[aria-pressed="true"] {
  background: rgba(124, 214, 178, 0.22);
  border-color: #9ce6cb;
  color: #ffffff;
}
.wex-actions {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 7px;
  margin-top: 10px;
}
.wex-time-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
}
.wex-note {
  margin: 8px 0 0;
  padding: 8px 10px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(213, 216, 181, 0.18);
  font-size: 12px;
  color: #cfe0d5;
}
.wex-cg-card {
  padding: 9px 10px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.22);
  background: rgba(255, 255, 255, 0.04);
  margin-bottom: 8px;
}
.wex-cg-card.done {
  border-color: rgba(156, 230, 203, 0.55);
  background: rgba(74, 168, 128, 0.14);
}
.wex-cg-card h4 {
  margin: 0 0 3px;
  font-size: 13px;
  color: #ffe8b8;
}
.wex-cg-card p {
  margin: 0 0 6px;
  font-size: 12px;
  color: #c8d8cd;
}
.wex-cg-row {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
.wex-cg-row button {
  padding: 5px 10px;
  border-radius: 8px;
  border: 1px solid rgba(213, 216, 181, 0.3);
  background: rgba(15, 42, 34, 0.85);
  color: #f4edd9;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
html.clean-view #webizen-explorer-bar,
html.clean-view #webizen-explorer-drawer {
  display: none !important;
}
`;
  document.head.appendChild(style);
}

function mountExplorerUi() {
  if (typeof document === "undefined" || document.getElementById("webizen-explorer-bar")) return;
  injectStyles();

  let profile = loadJson(CHAR_STORAGE_KEY, DEFAULT_PROFILE);
  let cgDone = loadJson(CG_STORAGE_KEY, { completed: [] });
  if (!Array.isArray(cgDone.completed)) cgDone.completed = [];
  let activeTab = "character";
  let activeTime = "golden";
  let inCar = true;

  const bar = document.createElement("div");
  bar.id = "webizen-explorer-bar";
  bar.setAttribute("role", "region");
  bar.setAttribute("aria-label", "Explorer character, Community Grounds, and bush time controls");
  document.body.appendChild(bar);

  const drawer = document.createElement("aside");
  drawer.id = "webizen-explorer-drawer";
  drawer.hidden = true;
  document.body.appendChild(drawer);

  function pushProfileToWasm() {
    saveJson(CHAR_STORAGE_KEY, profile);
    window.__webizenCharacterProfile = { ...profile };
    emit("character-config", {
      sex: profile.sex,
      name: profile.name,
      role: profile.role,
      height_scale: Number(profile.heightScale) || 1.0,
      field_kit: profile.fieldKit,
    });
  }

  function renderBar() {
    const sexLabel = profile.sex === "female" ? "Female" : "Male";
    const doneCount = cgDone.completed.length;
    const tObj = TIME_PRESETS.find((t) => t.id === activeTime) || TIME_PRESETS[3];
    bar.innerHTML = `
      <button type="button" data-act="toggle-drawer" data-tab="character">Explorer: ${profile.name} (${sexLabel})</button>
      <button type="button" data-act="toggle-car" class="wex-accent">${inCar ? "Step Out of Car (F)" : "Enter Car (F)"}</button>
      <button type="button" data-act="toggle-drawer" data-tab="grounds">Community Grounds (${doneCount}/${CG_MILESTONES.length})</button>
      <button type="button" data-act="toggle-drawer" data-tab="time">Bush Time: ${tObj.label}</button>
    `;
  }

  function renderDrawer() {
    if (drawer.hidden) return;
    const tObj = TIME_PRESETS.find((t) => t.id === activeTime) || TIME_PRESETS[3];

    let body = "";
    if (activeTab === "character") {
      body = `
        <div class="wex-field">
          <label>Character Body / Frame (SKL1 Articulated Rig)</label>
          <div class="wex-seg">
            <button type="button" data-sex="male" aria-pressed="${profile.sex === "male"}">Male Explorer</button>
            <button type="button" data-sex="female" aria-pressed="${profile.sex === "female"}">Female Explorer</button>
          </div>
        </div>
        <div class="wex-field">
          <label for="wex-name">Character Name</label>
          <input id="wex-name" type="text" maxlength="32" value="${String(profile.name || "").replaceAll('"', "&quot;")}">
        </div>
        <div class="wex-field">
          <label for="wex-role">Community Role</label>
          <select id="wex-role">
            ${ROLES.map((r) => `<option value="${r}" ${profile.role === r ? "selected" : ""}>${r}</option>`).join("")}
          </select>
        </div>
        <div class="wex-field">
          <label for="wex-kit">Field Kit</label>
          <select id="wex-kit">
            ${KITS.map((k) => `<option value="${k}" ${profile.fieldKit === k ? "selected" : ""}>${k}</option>`).join("")}
          </select>
        </div>
        <div class="wex-field">
          <label for="wex-height">Build / Stature Scale: ${Math.round((Number(profile.heightScale) || 1.0) * 100)}%</label>
          <input id="wex-height" type="range" min="0.92" max="1.08" step="0.02" value="${Number(profile.heightScale) || 1.0}" style="width:100%">
        </div>
        <div class="wex-actions">
          <button type="button" data-act="toggle-car">${inCar ? "Get Out & Walk (F)" : "Get In Car (F)"}</button>
          <button type="button" data-act="toggle-view">1st / 3rd Person (V)</button>
          <button type="button" data-act="char-interact">Inspect / Work (E)</button>
          <button type="button" data-act="char-wave">Wave / Greet (Q)</button>
        </div>
        <p class="wex-note">Step out of the Passat (<strong>F</strong>) to walk anywhere across the valley in 3rd-person (WASD + Shift run, drag to look, <strong>E</strong> to interact, <strong>Q</strong> to wave). Your character switches live between Male and Female SKL1 skeletal rigs.</p>
      `;
    } else if (activeTab === "grounds") {
      const doneSet = new Set(cgDone.completed);
      body = `
        <div class="wex-actions" style="margin-top:0;margin-bottom:10px;">
          <button type="button" data-act="goto-grounds">Drive / Go to Community Grounds</button>
          <button type="button" data-act="goto-field-studio">Return to Field Studio</button>
        </div>
        <p class="wex-note" style="margin-top:0;margin-bottom:10px;"><strong>Establishing the Community Grounds</strong> (${doneSet.size}/${CG_MILESTONES.length} established) — updating Maslow's Challenge inside the Cotter valley open world. Walk or drive to each station and press <strong>E</strong> or mark it established below.</p>
        ${CG_MILESTONES.map((m) => {
          const isDone = doneSet.has(m.id);
          return `
            <div class="wex-cg-card ${isDone ? "done" : ""}">
              <h4>${isDone ? "✓ " : ""}${m.title}</h4>
              <p>${m.detail}</p>
              <div class="wex-cg-row">
                <button type="button" data-cg-visit="${m.id}">Visit Station</button>
                <button type="button" data-cg-toggle="${m.id}">${isDone ? "Established ✓" : "Establish Here (Work)"}</button>
              </div>
            </div>
          `;
        }).join("")}
      `;
    } else {
      body = `
        <div class="wex-time-grid">
          ${TIME_PRESETS.map((t) => `
            <button type="button" data-time="${t.id}" aria-pressed="${activeTime === t.id}">
              ${t.label}<br><small style="opacity:.75;font-weight:400">${t.hour}</small>
            </button>
          `).join("")}
        </div>
        <p class="wex-note"><strong>${tObj.label} (${tObj.hour}):</strong> ${tObj.wildlife}</p>
        <p class="wex-note">In the Australian bush, birds (magpies, ravens, fairywrens, cockatoos &amp; kookaburras) appear intermittently through the day, while kangaroos, wallabies, wombats &amp; platypus emerge mainly at <strong>Dawn</strong>, <strong>Golden Hour</strong>, and <strong>Dusk</strong> — resting calmly between brief natural movements.</p>
      `;
    }

    drawer.innerHTML = `
      <div class="wex-head">
        <h2>Webizen Explorer &amp; Community Grounds</h2>
        <button type="button" class="wex-close" data-act="close">Close</button>
      </div>
      <div class="wex-tabs" role="tablist">
        <button type="button" role="tab" data-tab="character" aria-selected="${activeTab === "character"}">Character</button>
        <button type="button" role="tab" data-tab="grounds" aria-selected="${activeTab === "grounds"}">Community Grounds</button>
        <button type="button" role="tab" data-tab="time" aria-selected="${activeTab === "time"}">Bush Time</button>
      </div>
      ${body}
    `;
  }

  function handleAction(btn) {
    const act = btn.dataset.act;
    if (act === "toggle-drawer") {
      const tab = btn.dataset.tab || "character";
      if (!drawer.hidden && activeTab === tab) {
        drawer.hidden = true;
      } else {
        activeTab = tab;
        drawer.hidden = false;
        renderDrawer();
      }
      return;
    }
    if (act === "close") {
      drawer.hidden = true;
      return;
    }
    if (act === "toggle-car") {
      emit("drive-toggle", { active: !inCar });
      return;
    }
    if (act === "toggle-view") {
      emit("character-action", { action: "toggle-perspective" });
      return;
    }
    if (act === "char-interact") {
      emit("character-action", { action: "interact" });
      return;
    }
    if (act === "char-wave") {
      emit("character-action", { action: "wave" });
      return;
    }
    if (act === "goto-grounds") {
      emit("tour-stop", { stop: "community-grounds" });
      return;
    }
    if (act === "goto-field-studio") {
      emit("tour-stop", { stop: "cotter-field-studio" });
      return;
    }
  }

  bar.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (btn) handleAction(btn);
  });

  drawer.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    if (btn.dataset.tab) {
      activeTab = btn.dataset.tab;
      renderDrawer();
      return;
    }
    if (btn.dataset.sex) {
      profile.sex = btn.dataset.sex === "female" ? "female" : "male";
      pushProfileToWasm();
      renderBar();
      renderDrawer();
      return;
    }
    if (btn.dataset.time) {
      activeTime = btn.dataset.time;
      emit("time-of-day-set", { preset: activeTime });
      renderBar();
      renderDrawer();
      return;
    }
    if (btn.dataset.cgVisit) {
      const m = CG_MILESTONES.find((item) => item.id === btn.dataset.cgVisit);
      if (m) {
        emit("tour-stop", { x: m.coords[0], z: m.coords[1], label: m.station });
      }
      return;
    }
    if (btn.dataset.cgToggle) {
      const id = btn.dataset.cgToggle;
      const set = new Set(cgDone.completed);
      if (set.has(id)) set.delete(id);
      else set.add(id);
      cgDone.completed = [...set];
      saveJson(CG_STORAGE_KEY, cgDone);
      emit("character-action", { action: "interact" });
      emit("community-grounds-milestone", { id, completed: set.has(id), total: set.size });
      renderBar();
      renderDrawer();
      return;
    }
    handleAction(btn);
  });

  drawer.addEventListener("input", (e) => {
    const t = e.target;
    if (t.id === "wex-name") {
      profile.name = t.value.trim() || "Explorer";
      pushProfileToWasm();
      renderBar();
    } else if (t.id === "wex-height") {
      profile.heightScale = Number(t.value) || 1.0;
      pushProfileToWasm();
      const lbl = drawer.querySelector('label[for="wex-height"]');
      if (lbl) lbl.textContent = `Build / Stature Scale: ${Math.round(profile.heightScale * 100)}%`;
    }
  });

  drawer.addEventListener("change", (e) => {
    const t = e.target;
    if (t.id === "wex-role") {
      profile.role = t.value;
      pushProfileToWasm();
    } else if (t.id === "wex-kit") {
      profile.fieldKit = t.value;
      pushProfileToWasm();
    }
  });

  window.addEventListener("webizen:vehicle-state", (e) => {
    const nextInCar = Boolean(e?.detail?.driving);
    if (nextInCar !== inCar) {
      inCar = nextInCar;
      renderBar();
      if (!drawer.hidden && activeTab === "character") renderDrawer();
    }
  });

  window.addEventListener("webizen:time-of-day", (e) => {
    const p = e?.detail?.preset;
    if (typeof p === "string" && p !== activeTime) {
      activeTime = p;
      renderBar();
      if (!drawer.hidden && activeTab === "time") renderDrawer();
    }
  });

  renderBar();
  // Push saved character profile once WASM runtime finishes booting
  setTimeout(pushProfileToWasm, 1200);
  setTimeout(pushProfileToWasm, 3500);

  // Support deep links like /?stop=community-grounds
  const stopParam = new URLSearchParams(location.search).get("stop");
  if (stopParam === "community-grounds") {
    setTimeout(() => emit("tour-stop", { stop: "community-grounds" }), 2200);
  }
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", mountExplorerUi, { once: true });
} else {
  mountExplorerUi();
}
