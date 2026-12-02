/*
 * Webizen Open-World — Civics.au Role, Budget & Explainable "Why" Decision UI (OW-08A)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 * Pack: /data/ewm/packs/civics-welfare/pack.json (`webizen.world-pack/v1`)
 * State: local-only `webizen.life-chapter-role/v1` (localStorage + optional OPFS mirror)
 */

const PACK_ID = "civics-welfare";
const DEFAULT_PACK_URL = "/data/ewm/packs/civics-welfare/pack.json";
const STORAGE_KEY = "webizen.civics-welfare.life-chapter-role.v1";
const OPFS_FILENAME = "civics-welfare-life-chapter-role.v1.json";

const RIG_OPTIONS = [
  { id: "passat-b7-solo", label: "Passat B7 + Tent / Swag (4.77 m)", length_m: 4.77 },
  { id: "passat-b7-jayco", label: "Passat B7 + Jayco Camper (9.90 m)", length_m: 9.9 },
  { id: "campervan-hiace", label: "HiAce High-Roof Campervan (5.38 m)", length_m: 5.38 },
  { id: "4wd-caravan", label: "4WD Dual-Cab + Caravan (12.40 m)", length_m: 12.4 },
];

const LIFE_CHAPTER_TEMPLATES = [
  { id: "prefer-not-to-disclose", label: "Prefer not to disclose (private default)" },
  { id: "transition-rebuilding", label: "Rest, recovery, or housing transition" },
  { id: "study-apprenticeship", label: "Study, training, or apprenticeship" },
  { id: "family-care-stability", label: "Family continuity or care planning" },
  { id: "community-contributor", label: "Community project or cooperative repair" },
];

const GATE_LABELS = {
  shacl: "SHACL",
  deontic: "Deontic",
  n3: "N3",
  "linear-budget": "Linear Budget",
  epistemic: "Epistemic",
  paraconsistent: "Paraconsistent",
};

const SCOPE_LABELS = {
  person: "Person",
  community: "Community",
  project: "Project / Council",
  ecology: "Ecology",
  delayed: "Delayed",
};

const CERTAINTY_LABELS = {
  known: "Known",
  likely: "Likely",
  disputed: "Disputed",
  uncertain: "Uncertain",
};

let activeUiHandle = null;

function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function formatAud(amount) {
  if (!Number.isFinite(amount)) return "$0";
  const abs = Math.abs(amount);
  const sign = amount < 0 ? "-" : "";
  if (abs >= 1_000_000) {
    return `${sign}$${(abs / 1_000_000).toFixed(2)}M`;
  }
  return `${sign}$${Math.round(abs).toLocaleString("en-AU")}`;
}

function formatSignedAud(amount) {
  if (!Number.isFinite(amount) || amount === 0) return "$0";
  const prefix = amount > 0 ? "+" : "-";
  const abs = Math.abs(amount);
  if (abs >= 1_000_000) {
    return `${prefix}$${(abs / 1_000_000).toFixed(2)}M`;
  }
  return `${prefix}$${Math.round(abs).toLocaleString("en-AU")}`;
}

function emitBridge(name, detail) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(`webizen:${name}`, { detail }));
}

function injectStyles() {
  if (typeof document === "undefined") return;
  if (document.getElementById("webizen-civics-decision-styles")) return;
  const style = document.createElement("style");
  style.id = "webizen-civics-decision-styles";
  style.textContent = `
#webizen-civics-launcher {
  position: fixed;
  z-index: 16;
  right: max(14px, env(safe-area-inset-right));
  bottom: max(16px, env(safe-area-inset-bottom));
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 40px;
  padding: 8px 14px;
  border-radius: 999px;
  border: 1px solid rgba(239, 204, 142, 0.55);
  background: linear-gradient(175deg, rgba(11, 32, 27, 0.92), rgba(7, 21, 18, 0.96));
  color: #f5eedb;
  font: 600 13px/1.2 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  box-shadow: 0 14px 34px rgba(3, 14, 11, 0.56);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  cursor: pointer;
}
#webizen-civics-launcher:hover,
#webizen-civics-launcher:focus-visible {
  border-color: #ffd484;
  outline: 2px solid rgba(156, 230, 203, 0.45);
  outline-offset: 2px;
}
#webizen-civics-launcher .wciv-dot {
  width: 8px;
  height: 8px;
  border-radius: 999px;
  background: #9ce6cb;
  flex: none;
}
#webizen-civics-launcher[data-pack-active="true"] .wciv-dot {
  background: #ffd484;
}
html.clean-view #webizen-civics-launcher {
  display: none !important;
}

#webizen-civics-panel {
  position: fixed;
  z-index: 30;
  top: max(14px, env(safe-area-inset-top));
  right: max(14px, env(safe-area-inset-right));
  bottom: max(14px, env(safe-area-inset-bottom));
  width: min(500px, calc(100vw - 28px));
  display: flex;
  flex-direction: column;
  border-radius: 18px;
  border: 1px solid rgba(213, 216, 181, 0.3);
  background: linear-gradient(180deg, rgba(11, 32, 27, 0.96), rgba(6, 19, 16, 0.98));
  color: #f5eedb;
  font: 400 13px/1.45 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  box-shadow: 0 24px 60px rgba(2, 10, 8, 0.72);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  overflow: hidden;
}
#webizen-civics-panel[hidden] {
  display: none !important;
}
#webizen-civics-panel *,
#webizen-civics-panel *::before,
#webizen-civics-panel *::after {
  box-sizing: border-box;
}

.wciv-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 16px 10px;
  border-bottom: 1px solid rgba(213, 216, 181, 0.18);
}
.wciv-eyebrow {
  margin: 0 0 2px;
  font-size: 11px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: #9ce6cb;
  font-weight: 700;
}
.wciv-title {
  margin: 0;
  font-size: 16px;
  line-height: 1.25;
  color: #f5eedb;
}
.wciv-icon-btn {
  min-width: 32px;
  min-height: 32px;
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid rgba(213, 216, 181, 0.28);
  background: rgba(18, 49, 41, 0.72);
  color: #f5eedb;
  font-size: 12px;
  cursor: pointer;
}
.wciv-icon-btn:hover,
.wciv-icon-btn:focus-visible {
  border-color: #efcc8e;
  outline: 2px solid rgba(156, 230, 203, 0.4);
}

.wciv-notice {
  margin: 8px 16px 0;
  padding: 7px 10px;
  border-radius: 10px;
  border: 1px solid rgba(239, 204, 142, 0.35);
  background: rgba(239, 204, 142, 0.09);
  color: #efcc8e;
  font-size: 11.5px;
  line-height: 1.35;
}

.wciv-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 12px 16px 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.wciv-section {
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px solid rgba(213, 216, 181, 0.18);
  background: rgba(18, 49, 41, 0.55);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.wciv-section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.wciv-section-title {
  margin: 0;
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: #c2cfb9;
}

.wciv-role-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
}
.wciv-role-btn {
  padding: 8px 8px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.24);
  background: rgba(7, 21, 18, 0.65);
  color: #f5eedb;
  text-align: left;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.wciv-role-btn strong {
  font-size: 12px;
  line-height: 1.2;
}
.wciv-role-btn span {
  font-size: 10.5px;
  color: #c2cfb9;
}
.wciv-role-btn[aria-pressed="true"] {
  border-color: #9ce6cb;
  background: rgba(29, 77, 63, 0.85);
}

.wciv-field-row {
  display: grid;
  grid-template-columns: 1fr;
  gap: 6px;
}
.wciv-label {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  color: #c2cfb9;
}
.wciv-select,
.wciv-input {
  width: 100%;
  padding: 6px 8px;
  border-radius: 8px;
  border: 1px solid rgba(213, 216, 181, 0.28);
  background: rgba(7, 21, 18, 0.88);
  color: #f5eedb;
  font: inherit;
  font-size: 12px;
}
.wciv-check-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: #f5eedb;
}

.wciv-scopes-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}
@media (max-width: 520px) {
  .wciv-role-grid,
  .wciv-scopes-grid {
    grid-template-columns: 1fr;
  }
}
.wciv-scope-card {
  padding: 8px 9px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.2);
  background: rgba(7, 21, 18, 0.72);
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.wciv-scope-card h4 {
  margin: 0;
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: #9ce6cb;
}
.wciv-metric {
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: #f5eedb;
}
.wciv-metric small {
  color: #c2cfb9;
  font-size: 10.5px;
}

.wciv-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.wciv-tab-btn {
  padding: 5px 9px;
  border-radius: 999px;
  border: 1px solid rgba(213, 216, 181, 0.25);
  background: rgba(7, 21, 18, 0.65);
  color: #c2cfb9;
  font-size: 11.5px;
  cursor: pointer;
}
.wciv-tab-btn[aria-selected="true"] {
  border-color: #efcc8e;
  color: #ffd484;
  background: rgba(41, 61, 49, 0.9);
}

.wciv-prompt {
  margin: 0;
  font-size: 13px;
  color: #f5eedb;
}
.wciv-choices {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.wciv-choice-card {
  padding: 10px 11px;
  border-radius: 10px;
  border: 1px solid rgba(213, 216, 181, 0.26);
  background: rgba(7, 21, 18, 0.76);
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.wciv-choice-btn {
  width: 100%;
  padding: 7px 10px;
  border-radius: 8px;
  border: 1px solid rgba(156, 230, 203, 0.45);
  background: rgba(25, 71, 58, 0.86);
  color: #f5eedb;
  font: 600 12.5px/1.3 system-ui, sans-serif;
  text-align: left;
  cursor: pointer;
}
.wciv-choice-btn:hover:not(:disabled),
.wciv-choice-btn:focus-visible:not(:disabled) {
  border-color: #ffd484;
  background: rgba(34, 92, 75, 0.95);
}
.wciv-choice-btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.wciv-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.wciv-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 6px;
  border-radius: 999px;
  font-size: 10.5px;
  font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
  border: 1px solid rgba(213, 216, 181, 0.24);
  background: rgba(18, 49, 41, 0.72);
  color: #9ce6cb;
}
.wciv-chip[data-gate="paraconsistent"],
.wciv-chip[data-certainty="disputed"] {
  color: #ff9b85;
  border-color: rgba(255, 155, 133, 0.45);
}
.wciv-chip[data-certainty="likely"],
.wciv-chip[data-certainty="uncertain"] {
  color: #efcc8e;
  border-color: rgba(239, 204, 142, 0.4);
}

.wciv-effects-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.wciv-effect-item {
  font-size: 11.5px;
  color: #d8e1ce;
  line-height: 1.35;
}

.wciv-receipt {
  padding: 10px 11px;
  border-radius: 10px;
  border: 1px solid rgba(156, 230, 203, 0.4);
  background: rgba(9, 28, 23, 0.9);
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.wciv-receipt[data-verdict="held"] {
  border-color: rgba(239, 204, 142, 0.55);
}
.wciv-receipt[data-verdict="refused"] {
  border-color: rgba(217, 87, 69, 0.7);
}
.wciv-verdict {
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: #9ce6cb;
}
.wciv-receipt[data-verdict="held"] .wciv-verdict {
  color: #efcc8e;
}
.wciv-receipt[data-verdict="refused"] .wciv-verdict {
  color: #ff9b85;
}
.wciv-iri {
  font: 400 10.5px/1.3 ui-monospace, "Cascadia Mono", Consolas, monospace;
  color: #9bb3a5;
  word-break: break-all;
}
.wciv-log-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 5px;
  max-height: 170px;
  overflow-y: auto;
}
.wciv-log-item {
  padding: 6px 8px;
  border-radius: 8px;
  border: 1px solid rgba(213, 216, 181, 0.16);
  background: rgba(7, 21, 18, 0.65);
  font-size: 11.5px;
}
.wciv-actions-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.wciv-muted {
  color: #c2cfb9;
  font-size: 11.5px;
  margin: 0;
}
`;
  document.head.appendChild(style);
}

function buildInitialState(pack, roleId = "person-rebuilding") {
  const roles = Array.isArray(pack?.roles) ? pack.roles : [];
  const role = roles.find((r) => r.id === roleId) || roles[0] || {
    id: "person-rebuilding",
    perspective: "person-rebuilding",
    default_rig_id: "passat-b7-jayco",
    initial_ledger: {},
  };
  const l = role.initial_ledger || {};
  const now = new Date().toISOString();
  const isOfficer = role.perspective === "council-officer";
  const isSteward = role.perspective === "community-steward";

  return {
    schema: "webizen.life-chapter-role/v1",
    profile_id: "local-walkabout-profile",
    storage_scope: "local-private-opfs",
    role_id: role.id,
    perspective: role.perspective,
    created_at: now,
    revised_at: now,
    selected_rig_id: role.default_rig_id || "passat-b7-jayco",
    life_chapter: {
      template_id: "prefer-not-to-disclose",
      goals: [],
      constraints: [],
      prefer_not_to_disclose: true,
    },
    position_enu_m: [330.0, 55.1],
    ledgers: {
      person: {
        cash_aud: Number.isFinite(l.person_cash_aud) ? l.person_cash_aud : 1200,
        weekly_income_aud: Number.isFinite(l.person_weekly_income_aud) ? l.person_weekly_income_aud : 600,
        weekly_expenses_aud: isOfficer ? 980 : isSteward ? 540 : 320,
        shelter_status: isOfficer || isSteward ? "stable-housing" : "vehicle-solo",
        skills: [],
      },
      community: {
        treasury_aud: Number.isFinite(l.community_treasury_aud) ? l.community_treasury_aud : 45000,
        available_bays: Number.isFinite(l.available_ground_bays) ? l.available_ground_bays : 12,
        occupied_bays: isOfficer ? 0 : 5,
        active_agreements: [],
        recorded_dissents: [],
      },
      project: {
        council_capex_remaining_aud: Number.isFinite(l.council_capex_budget_aud)
          ? l.council_capex_budget_aud
          : 1850000,
        council_annual_opex_aud: Number.isFinite(l.council_annual_opex_aud)
          ? l.council_annual_opex_aud
          : 240000,
        waitlist_households: Number.isFinite(l.housing_waitlist_households)
          ? l.housing_waitlist_households
          : 320,
        ground_status: isOfficer ? "proposed" : "operating",
      },
    },
    commitments: [],
    event_log: [],
  };
}

function loadLocalState(pack) {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && parsed.schema === "webizen.life-chapter-role/v1" && parsed.ledgers?.person) {
        return parsed;
      }
    }
  } catch {
    // Ignore storage read errors in restricted contexts
  }
  return buildInitialState(pack, "person-rebuilding");
}

async function persistLocalState(state) {
  const payload = JSON.stringify(state, null, 2);
  try {
    window.localStorage.setItem(STORAGE_KEY, payload);
  } catch {
    // Ignore quota / privacy mode failures
  }
  try {
    if (typeof navigator !== "undefined" && navigator.storage?.getDirectory) {
      const root = await navigator.storage.getDirectory();
      const handle = await root.getFileHandle(OPFS_FILENAME, { create: true });
      const writable = await handle.createWritable();
      await writable.write(payload);
      await writable.close();
    }
  } catch {
    // OPFS is optional best-effort local mirror
  }
}

function defaultScenarioForRole(pack, roleId) {
  const scenarios = Array.isArray(pack?.scenarios) ? pack.scenarios : [];
  return (
    scenarios.find((s) => Array.isArray(s.applicable_roles) && s.applicable_roles.includes(roleId)) ||
    scenarios[0] ||
    null
  );
}

function evaluateChoiceLocally(pack, state, scenario, node, choice) {
  const gates = Array.isArray(choice.logic_gates) ? choice.logic_gates : ["n3"];
  const effects = Array.isArray(choice.effects) ? choice.effects : [];
  const nextLedgers = structuredClone(state.ledgers);
  const nextCommitments = [...(state.commitments || [])];
  let verdict = "accepted";
  const reasons = [];

  if (Number.isFinite(choice.min_cash_aud) && nextLedgers.person.cash_aud < choice.min_cash_aud) {
    verdict = "refused";
    reasons.push(
      `Linear Budget gate refused: requires ${formatAud(choice.min_cash_aud)} cash buffer, currently ${formatAud(nextLedgers.person.cash_aud)}.`
    );
  }

  // Check bay rig-length & park state for Community Ground bay deployment
  if (choice.id === "bay-community-ground") {
    const rig = RIG_OPTIONS.find((r) => r.id === state.selected_rig_id) || RIG_OPTIONS[1];
    const station = (pack?.stations || []).find((st) => st.id === "community-grounds");
    const maxLen = station?.max_rig_length_m ?? 16.0;
    const veh = typeof window !== "undefined" ? window.__webizenVehicleState : null;
    if (rig.length_m > maxLen) {
      verdict = "refused";
      reasons.push(`SHACL/N3 bay fit failed: rig length ${rig.length_m} m exceeds ${maxLen} m.`);
    } else if (veh && Number.isFinite(veh.speed_kmh) && Math.abs(veh.speed_kmh) > 1.5) {
      verdict = "held";
      reasons.push("Deontic bay gate held: vehicle is still moving (> 1 km/h). Park before deploying camp (K).");
    }
  }

  if (verdict === "accepted") {
    for (const eff of effects) {
      const dAud = Number.isFinite(eff.delta_aud) ? eff.delta_aud : 0;
      const dWeekly = Number.isFinite(eff.delta_weekly_aud) ? eff.delta_weekly_aud : 0;
      const dBays = Number.isFinite(eff.delta_bays) ? eff.delta_bays : 0;
      const dWait = Number.isFinite(eff.delta_waitlist) ? eff.delta_waitlist : 0;

      if (eff.scope === "person") {
        nextLedgers.person.cash_aud += dAud;
        if (dWeekly < 0) nextLedgers.person.weekly_expenses_aud += Math.abs(dWeekly);
        else if (dWeekly > 0) nextLedgers.person.weekly_expenses_aud = Math.max(0, nextLedgers.person.weekly_expenses_aud - dWeekly);
      } else if (eff.scope === "community") {
        nextLedgers.community.treasury_aud += dAud;
        nextLedgers.community.available_bays = Math.max(0, nextLedgers.community.available_bays + dBays);
      } else if (eff.scope === "project" || eff.scope === "delayed") {
        nextLedgers.project.council_capex_remaining_aud = Math.max(
          0,
          nextLedgers.project.council_capex_remaining_aud + dAud
        );
        if (dWeekly !== 0) {
          nextLedgers.project.council_annual_opex_aud = Math.max(
            0,
            nextLedgers.project.council_annual_opex_aud + Math.round(-dWeekly * 52)
          );
        }
        nextLedgers.project.waitlist_households = Math.max(
          0,
          nextLedgers.project.waitlist_households + dWait
        );
      }

      if (eff.summary) reasons.push(`[${SCOPE_LABELS[eff.scope] || eff.scope}] ${eff.summary}`);
    }

    if (choice.id === "bay-community-ground") {
      nextLedgers.person.shelter_status = "community-ground-bay";
      nextLedgers.community.occupied_bays += 1;
      nextCommitments.push({
        id: "commit-community-bay",
        statement: "Allocated $15/night Community Ground powered bay with 90-day flex stay cap.",
        status: "active",
      });
    } else if (choice.id === "bay-commercial-park") {
      nextLedgers.person.shelter_status = "transitional";
    } else if (choice.id === "bay-ad-hoc-camp") {
      nextLedgers.person.shelter_status = "unhoused-ad-hoc";
    } else if (choice.id === "approve-full-hub") {
      nextLedgers.project.ground_status = "full-approved";
    } else if (choice.id === "stage-pilot-10") {
      nextLedgers.project.ground_status = "pilot-approved";
    } else if (choice.id === "approve-conditional") {
      nextLedgers.project.ground_status = "full-approved";
    } else if (choice.id === "refuse-defer") {
      nextLedgers.project.ground_status = "refused";
      verdict = "held";
    } else if (choice.id === "bypass-consultation") {
      nextLedgers.community.recorded_dissents.push(
        "Mara & Eli logged access/maintenance dissent prior to contract award."
      );
      verdict = "held";
    } else if (choice.id === "claim-solo-credit") {
      nextLedgers.community.recorded_dissents.push(
        "Paraconsistent attribution dispute: solo-credit claim conflicts with workshop crew provenance."
      );
      verdict = "held";
    } else if (choice.id === "leave-dispute-open") {
      verdict = "held";
    } else if (choice.id === "enact-restitution") {
      nextLedgers.community.active_agreements.push(
        "Restitution & UDHR Art. 27 co-author attribution restored."
      );
    } else if (choice.id === "fair-shared-contract" || choice.id === "voluntary-contribution-placement") {
      nextLedgers.community.active_agreements.push(choice.label);
    }
  }

  const seq = (state.event_log?.length || 0) + 1;
  return {
    seq,
    pack_id: PACK_ID,
    scenario_id: scenario.id,
    node_id: node.id,
    choice_id: choice.id,
    action_iri: choice.action_iri,
    verdict,
    logic_gates: gates,
    why: reasons.join(" "),
    effects,
    ledgers: nextLedgers,
    next_commitments: nextCommitments,
    next_node_id: verdict === "refused" ? node.id : choice.next_node_id ?? null,
  };
}

export function initCivicsDecisionUI(options = {}) {
  if (typeof window === "undefined" || typeof document === "undefined") return null;
  if (activeUiHandle) return activeUiHandle;

  injectStyles();

  const packUrl = options.packUrl || DEFAULT_PACK_URL;
  let pack = null;
  let state = loadLocalState(null);
  let activePackId = "free-roam";
  let activeScenarioId = "walkabout-first-week";
  let currentNodeByScenario = new Map();
  let lastReceipt = null;
  let pendingTimers = new Map();
  let isOpen = false;
  let destroyed = false;
  let stationNotice = "";

  const launcher = document.createElement("button");
  launcher.id = "webizen-civics-launcher";
  launcher.type = "button";
  launcher.setAttribute("aria-expanded", "false");
  launcher.setAttribute("aria-controls", "webizen-civics-panel");
  launcher.dataset.packActive = "false";
  launcher.innerHTML = `<span class="wciv-dot" aria-hidden="true"></span><span>Civics &amp; Why</span>`;
  document.body.appendChild(launcher);

  const panel = document.createElement("aside");
  panel.id = "webizen-civics-panel";
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-label", "Civics.au Role, Budget and Why Decision Panel");
  panel.setAttribute("aria-hidden", "true");
  panel.hidden = true;
  document.body.appendChild(panel);

  async function ensurePackLoaded() {
    if (pack) return pack;
    try {
      const res = await fetch(packUrl, { cache: "no-cache" });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      pack = await res.json();
      if (!state.event_log?.length && state.role_id) {
        const fresh = buildInitialState(pack, state.role_id);
        state = {
          ...fresh,
          life_chapter: state.life_chapter || fresh.life_chapter,
          selected_rig_id: state.selected_rig_id || fresh.selected_rig_id,
        };
      }
      if (!currentNodeByScenario.size) {
        for (const sc of pack.scenarios || []) {
          currentNodeByScenario.set(sc.id, sc.start_node_id);
        }
      }
      const defSc = defaultScenarioForRole(pack, state.role_id);
      if (defSc) activeScenarioId = defSc.id;
    } catch (err) {
      stationNotice = `Could not load Civics pack manifest (${err.message}).`;
    }
    return pack;
  }

  function currentScenario() {
    if (!pack?.scenarios?.length) return null;
    return pack.scenarios.find((s) => s.id === activeScenarioId) || pack.scenarios[0];
  }

  function currentNode(scenario) {
    if (!scenario?.nodes?.length) return null;
    const targetId = currentNodeByScenario.get(scenario.id);
    if (targetId === null) return null;
    return scenario.nodes.find((n) => n.id === targetId) || scenario.nodes[0];
  }

  function open() {
    isOpen = true;
    panel.hidden = false;
    panel.setAttribute("aria-hidden", "false");
    launcher.setAttribute("aria-expanded", "true");
    ensurePackLoaded().then(() => render());
  }

  function close() {
    isOpen = false;
    panel.hidden = true;
    panel.setAttribute("aria-hidden", "true");
    launcher.setAttribute("aria-expanded", "false");
  }

  function toggle() {
    if (isOpen) close();
    else open();
  }

  function applyReceipt(receipt) {
    if (!receipt || receipt.pack_id !== PACK_ID) return;
    lastReceipt = receipt;
    if (receipt.ledgers && receipt.ledgers.person && receipt.ledgers.community && receipt.ledgers.project) {
      state.ledgers = receipt.ledgers;
    }
    if (Array.isArray(receipt.next_commitments)) {
      state.commitments = receipt.next_commitments;
    }
    state.revised_at = new Date().toISOString();
    const seq = Number.isFinite(receipt.seq) ? receipt.seq : (state.event_log?.length || 0) + 1;
    const exists = (state.event_log || []).some((e) => e.seq === seq && e.choice_id === receipt.choice_id);
    if (!exists) {
      state.event_log = [
        ...(state.event_log || []),
        {
          seq,
          timestamp: new Date().toISOString(),
          pack_id: PACK_ID,
          scenario_id: receipt.scenario_id,
          choice_id: receipt.choice_id,
          action_iri: receipt.action_iri || `https://webizen.au/packs/civics-welfare#${receipt.choice_id}`,
          verdict: receipt.verdict || "accepted",
          logic_gates: Array.isArray(receipt.logic_gates) ? receipt.logic_gates : [],
          receipt_summary: receipt.why || "",
        },
      ];
    }
    if ("next_node_id" in receipt && receipt.scenario_id) {
      currentNodeByScenario.set(receipt.scenario_id, receipt.next_node_id);
    }
    persistLocalState(state);
    if (isOpen) render();
  }

  function selectRole(roleId) {
    if (!pack) return;
    const role = (pack.roles || []).find((r) => r.id === roleId);
    if (!role) return;
    const fresh = buildInitialState(pack, role.id);
    state = {
      ...fresh,
      life_chapter: state.life_chapter,
      event_log: state.event_log || [],
    };
    const sc = defaultScenarioForRole(pack, role.id);
    if (sc) {
      activeScenarioId = sc.id;
      currentNodeByScenario.set(sc.id, sc.start_node_id);
    }
    persistLocalState(state);
    emitBridge("rig-select", { rig_id: state.selected_rig_id, spawn_id: pack.entry_spawn });
    emitBridge("role-select", {
      pack_id: PACK_ID,
      role_id: state.role_id,
      perspective: state.perspective,
      rig_id: state.selected_rig_id,
      life_chapter: state.life_chapter,
    });
    render();
  }

  function selectRig(rigId) {
    state.selected_rig_id = rigId;
    state.revised_at = new Date().toISOString();
    persistLocalState(state);
    emitBridge("rig-select", { rig_id: rigId });
    emitBridge("role-select", {
      pack_id: PACK_ID,
      role_id: state.role_id,
      perspective: state.perspective,
      rig_id: rigId,
      life_chapter: state.life_chapter,
    });
    render();
  }

  function proposeChoice(scenario, node, choice) {
    const key = `${scenario.id}:${node.id}:${choice.id}`;
    emitBridge("decision-propose", {
      pack_id: PACK_ID,
      scenario_id: scenario.id,
      node_id: node.id,
      choice_id: choice.id,
      action_iri: choice.action_iri,
    });

    if (pendingTimers.has(key)) clearTimeout(pendingTimers.get(key));
    const timer = window.setTimeout(() => {
      pendingTimers.delete(key);
      if (destroyed) return;
      const receipt = evaluateChoiceLocally(pack, state, scenario, node, choice);
      emitBridge("decision-receipt", receipt);
    }, 120);
    pendingTimers.set(key, timer);
  }

  function resetState() {
    if (!pack) return;
    state = buildInitialState(pack, state.role_id);
    for (const sc of pack.scenarios || []) {
      currentNodeByScenario.set(sc.id, sc.start_node_id);
    }
    lastReceipt = null;
    persistLocalState(state);
    render();
  }

  function render() {
    if (!isOpen) return;
    if (!pack) {
      panel.innerHTML = `
        <header class="wciv-header">
          <div><p class="wciv-eyebrow">Civics.au · Maslow's Challenge</p><h2 class="wciv-title">Loading World Pack…</h2></div>
          <button type="button" class="wciv-icon-btn" data-civics-action="close" aria-label="Close panel">Close</button>
        </header>
        <div class="wciv-scroll"><p class="wciv-muted">${esc(stationNotice || "Fetching pack manifest…")}</p></div>
      `;
      return;
    }

    const sc = currentScenario();
    const node = currentNode(sc);
    const { person, community, project } = state.ledgers;
    const weeklyNet = person.weekly_income_aud - person.weekly_expenses_aud;
    const activeRig = RIG_OPTIONS.find((r) => r.id === state.selected_rig_id) || RIG_OPTIONS[1];
    const station = (pack.stations || []).find((st) => st.id === sc?.trigger?.station_id);

    const roleButtons = (pack.roles || [])
      .map(
        (r) => `
      <button type="button" class="wciv-role-btn" data-role-id="${esc(r.id)}" aria-pressed="${state.role_id === r.id}">
        <strong>${esc(r.label.split("—")[0].trim())}</strong>
        <span>${esc(r.perspective)}</span>
      </button>`
      )
      .join("");

    const rigOptions = RIG_OPTIONS.map(
      (r) => `<option value="${esc(r.id)}" ${r.id === state.selected_rig_id ? "selected" : ""}>${esc(r.label)}</option>`
    ).join("");

    const templateOptions = LIFE_CHAPTER_TEMPLATES.map(
      (t) => `<option value="${esc(t.id)}" ${t.id === state.life_chapter?.template_id ? "selected" : ""}>${esc(t.label)}</option>`
    ).join("");

    const scenarioTabs = (pack.scenarios || [])
      .map(
        (s) => `
      <button type="button" class="wciv-tab-btn" data-scenario-id="${esc(s.id)}" aria-selected="${sc?.id === s.id}">
        ${esc(s.title.split("—")[0].trim())}
      </button>`
      )
      .join("");

    let scenarioBodyHtml = "";
    if (!sc) {
      scenarioBodyHtml = `<p class="wciv-muted">No scenarios found in pack.</p>`;
    } else if (!node) {
      scenarioBodyHtml = `
        <div class="wciv-receipt" data-verdict="accepted">
          <span class="wciv-verdict">Scenario Path Complete</span>
          <p class="wciv-prompt">All decisions in <strong>${esc(sc.title)}</strong> have been recorded in your local replay log.</p>
          <div class="wciv-actions-row">
            <button type="button" class="wciv-icon-btn" data-civics-action="replay-scenario" data-scenario-id="${esc(sc.id)}">Replay This Scenario</button>
          </div>
        </div>
      `;
    } else {
      const choicesHtml = (node.choices || [])
        .map((ch) => {
          const disabledCash =
            Number.isFinite(ch.min_cash_aud) && person.cash_aud < ch.min_cash_aud;
          const gatesHtml = (ch.logic_gates || [])
            .map(
              (g) =>
                `<span class="wciv-chip" data-gate="${esc(g)}">${esc(GATE_LABELS[g] || g)}</span>`
            )
            .join("");
          const effectsHtml = (ch.effects || [])
            .map((ef) => {
              const deltas = [];
              if (Number.isFinite(ef.delta_aud) && ef.delta_aud !== 0) deltas.push(`${formatSignedAud(ef.delta_aud)}`);
              if (Number.isFinite(ef.delta_weekly_aud) && ef.delta_weekly_aud !== 0)
                deltas.push(`${formatSignedAud(ef.delta_weekly_aud)}/wk`);
              if (Number.isFinite(ef.delta_bays) && ef.delta_bays !== 0)
                deltas.push(`${ef.delta_bays > 0 ? "+" : ""}${ef.delta_bays} bays`);
              if (Number.isFinite(ef.delta_waitlist) && ef.delta_waitlist !== 0)
                deltas.push(`${ef.delta_waitlist > 0 ? "+" : ""}${ef.delta_waitlist} waitlist`);
              return `<li class="wciv-effect-item">
                <span class="wciv-chip" data-certainty="${esc(ef.certainty)}">${esc(SCOPE_LABELS[ef.scope] || ef.scope)} · ${esc(CERTAINTY_LABELS[ef.certainty] || ef.certainty)}${deltas.length ? ` · ${esc(deltas.join(", "))}` : ""}</span>
                ${esc(ef.summary)}
              </li>`;
            })
            .join("");

          return `
            <div class="wciv-choice-card">
              <button type="button" class="wciv-choice-btn" data-choice-id="${esc(ch.id)}" ${disabledCash ? "disabled" : ""}>
                ${esc(ch.label)}
              </button>
              ${disabledCash ? `<p class="wciv-muted">Requires ${esc(formatAud(ch.min_cash_aud))} cash buffer.</p>` : ""}
              <div class="wciv-chips">${gatesHtml}</div>
              <ul class="wciv-effects-list">${effectsHtml}</ul>
            </div>
          `;
        })
        .join("");

      scenarioBodyHtml = `
        <p class="wciv-prompt">${esc(node.prompt)}</p>
        <div class="wciv-choices">${choicesHtml}</div>
      `;
    }

    const receiptHtml = lastReceipt
      ? `
      <div class="wciv-receipt" data-verdict="${esc(lastReceipt.verdict || "accepted")}">
        <div class="wciv-section-head">
          <span class="wciv-verdict">Receipt #${esc(lastReceipt.seq)} · ${esc(lastReceipt.verdict || "accepted")}</span>
          <div class="wciv-chips">${(lastReceipt.logic_gates || []).map((g) => `<span class="wciv-chip" data-gate="${esc(g)}">${esc(GATE_LABELS[g] || g)}</span>`).join("")}</div>
        </div>
        <p class="wciv-prompt">${esc(lastReceipt.why || "")}</p>
        ${lastReceipt.action_iri ? `<div class="wciv-iri">Action: ${esc(lastReceipt.action_iri)}</div>` : ""}
        ${(lastReceipt.effects || [])
          .filter((ef) => ef.rule_iri)
          .map((ef) => `<div class="wciv-iri">Rule: ${esc(ef.rule_iri)}</div>`)
          .join("")}
      </div>
    `
      : `<p class="wciv-muted">Select any choice above to inspect its SHACL, Deontic, N3, and Linear Budget receipt.</p>`;

    const logHtml = (state.event_log || []).length
      ? `<ul class="wciv-log-list">${state.event_log
          .slice()
          .reverse()
          .map(
            (ev) => `<li class="wciv-log-item">
              <strong>#${esc(ev.seq)} [${esc(ev.verdict)}]</strong> ${esc(ev.scenario_id)} → <code>${esc(ev.choice_id)}</code>
              <div class="wciv-muted">${esc(ev.receipt_summary)}</div>
            </li>`
          )
          .join("")}</ul>`
      : `<p class="wciv-muted">No recorded events yet. All state remains private in local browser storage/OPFS.</p>`;

    panel.innerHTML = `
      <header class="wciv-header">
        <div>
          <p class="wciv-eyebrow">Civics.au · Maslow's Challenge</p>
          <h2 class="wciv-title">${esc(pack.title)}</h2>
        </div>
        <button type="button" class="wciv-icon-btn" data-civics-action="close" aria-label="Close panel">Esc · Close</button>
      </header>
      <div class="wciv-notice">${esc(pack.not_real_world_advice_notice || "Fictional scenario — not real-world financial, legal, medical, or service-eligibility advice.")}</div>
      <div class="wciv-scroll">
        <section class="wciv-section" aria-label="Role and LifeChapter selector">
          <div class="wciv-section-head">
            <h3 class="wciv-section-title">1. Perspective &amp; Rig</h3>
            <span class="wciv-chip">${esc(activeRig.length_m)} m rig</span>
          </div>
          <div class="wciv-role-grid">${roleButtons}</div>
          <label class="wciv-label">Living / Driving Rig
            <select class="wciv-select" data-civics-field="rig">${rigOptions}</select>
          </label>
          <details>
            <summary class="wciv-label" style="cursor:pointer;">Optional private LifeChapter (local only — never shared)</summary>
            <div class="wciv-field-row" style="margin-top:6px;">
              <label class="wciv-check-row">
                <input type="checkbox" data-civics-field="prefer-not" ${state.life_chapter?.prefer_not_to_disclose !== false ? "checked" : ""}>
                <span>Prefer not to disclose personal circumstances</span>
              </label>
              <label class="wciv-label">Chapter direction
                <select class="wciv-select" data-civics-field="template">${templateOptions}</select>
              </label>
              <label class="wciv-label">Optional personal goal note (local only)
                <input type="text" class="wciv-input" data-civics-field="goal-note" maxlength="120" placeholder="e.g. Stable $15/night base while studying" value="${esc((state.life_chapter?.goals || [])[0] || "")}">
              </label>
            </div>
          </details>
        </section>

        <section class="wciv-section" aria-label="Separated Person, Community, and Project ledgers">
          <div class="wciv-section-head">
            <h3 class="wciv-section-title">2. Separated 3-Scope Ledgers</h3>
            <span class="wciv-chip">No worth score</span>
          </div>
          <div class="wciv-scopes-grid">
            <div class="wciv-scope-card">
              <h4>Person</h4>
              <div class="wciv-metric">Cash: <strong>${esc(formatAud(person.cash_aud))}</strong></div>
              <div class="wciv-metric">Net/wk: <strong>${esc(formatSignedAud(weeklyNet))}</strong> <small>(+${esc(person.weekly_income_aud)} / -${esc(person.weekly_expenses_aud)})</small></div>
              <div class="wciv-metric"><small>Shelter: ${esc(person.shelter_status)}</small></div>
            </div>
            <div class="wciv-scope-card">
              <h4>Community</h4>
              <div class="wciv-metric">Treasury: <strong>${esc(formatAud(community.treasury_aud))}</strong></div>
              <div class="wciv-metric">Bays: <strong>${esc(community.available_bays)}</strong> free <small>(${esc(community.occupied_bays)} active)</small></div>
              <div class="wciv-metric"><small>Dissents: ${esc((community.recorded_dissents || []).length)}</small></div>
            </div>
            <div class="wciv-scope-card">
              <h4>Project / Council</h4>
              <div class="wciv-metric">Capex left: <strong>${esc(formatAud(project.council_capex_remaining_aud))}</strong></div>
              <div class="wciv-metric">Opex/yr: <strong>${esc(formatAud(project.council_annual_opex_aud))}</strong></div>
              <div class="wciv-metric"><small>Waitlist: ${esc(project.waitlist_households)} · ${esc(project.ground_status)}</small></div>
            </div>
          </div>
        </section>

        <section class="wciv-section" aria-label="Interactive scenario choices">
          <div class="wciv-section-head">
            <h3 class="wciv-section-title">3. Scenario &amp; Consequences</h3>
            ${
              station
                ? `<button type="button" class="wciv-icon-btn" data-civics-action="route-station" data-station-id="${esc(station.id)}">Route to ${esc(station.title.split(" ")[0])} ↗</button>`
                : ""
            }
          </div>
          <div class="wciv-tabs" role="tablist">${scenarioTabs}</div>
          ${stationNotice ? `<p class="wciv-muted">${esc(stationNotice)}</p>` : ""}
          ${scenarioBodyHtml}
        </section>

        <section class="wciv-section" aria-label="Explainable Why receipt and event log">
          <div class="wciv-section-head">
            <h3 class="wciv-section-title">4. Explainable "Why" Receipt</h3>
            <div class="wciv-actions-row">
              <button type="button" class="wciv-icon-btn" data-civics-action="reset">Reset</button>
            </div>
          </div>
          ${receiptHtml}
          <details>
            <summary class="wciv-label" style="cursor:pointer;">Replayable Local Event Log (${esc((state.event_log || []).length)})</summary>
            <div style="margin-top:6px;">${logHtml}</div>
          </details>
        </section>
      </div>
    `;
  }

  function onPanelClick(event) {
    const roleBtn = event.target.closest("[data-role-id]");
    if (roleBtn) {
      selectRole(roleBtn.dataset.roleId);
      return;
    }
    const tabBtn = event.target.closest("[data-scenario-id]:not([data-civics-action])");
    if (tabBtn) {
      activeScenarioId = tabBtn.dataset.scenarioId;
      render();
      return;
    }
    const choiceBtn = event.target.closest("[data-choice-id]");
    if (choiceBtn && pack) {
      const sc = currentScenario();
      const node = currentNode(sc);
      const ch = (node?.choices || []).find((c) => c.id === choiceBtn.dataset.choiceId);
      if (sc && node && ch) proposeChoice(sc, node, ch);
      return;
    }
    const actBtn = event.target.closest("[data-civics-action]");
    if (!actBtn) return;
    const act = actBtn.dataset.civicsAction;
    if (act === "close") close();
    else if (act === "reset") resetState();
    else if (act === "replay-scenario") {
      const sid = actBtn.dataset.scenarioId;
      const sc = (pack?.scenarios || []).find((s) => s.id === sid);
      if (sc) {
        currentNodeByScenario.set(sc.id, sc.start_node_id);
        render();
      }
    } else if (act === "route-station") {
      const st = (pack?.stations || []).find((s) => s.id === actBtn.dataset.stationId);
      if (st) {
        emitBridge("waypoint-set", {
          id: st.id,
          label: st.title,
          enu: st.position_enu_m,
        });
        stationNotice = `Waypoint set to ${st.title} (${Math.round(st.position_enu_m[0])}, ${Math.round(st.position_enu_m[1])} m).`;
        render();
      }
    }
  }

  function onPanelChange(event) {
    const field = event.target?.dataset?.civicsField;
    if (!field) return;
    if (field === "rig") {
      selectRig(event.target.value);
    } else if (field === "prefer-not") {
      state.life_chapter = {
        ...(state.life_chapter || {}),
        prefer_not_to_disclose: Boolean(event.target.checked),
      };
      persistLocalState(state);
    } else if (field === "template") {
      state.life_chapter = {
        ...(state.life_chapter || {}),
        template_id: event.target.value,
      };
      persistLocalState(state);
    } else if (field === "goal-note") {
      const val = event.target.value.trim();
      state.life_chapter = {
        ...(state.life_chapter || {}),
        goals: val ? [val] : [],
      };
      persistLocalState(state);
    }
  }

  function onPanelKeyDown(event) {
    if (event.key === "Escape" && isOpen) {
      event.stopPropagation();
      close();
      return;
    }
    if (
      isOpen &&
      event.target &&
      ["INPUT", "TEXTAREA", "SELECT"].includes(event.target.tagName)
    ) {
      event.stopPropagation();
    }
  }

  function onDocumentKeyDown(event) {
    if (event.key === "Escape" && isOpen) {
      close();
    }
  }

  const onPackSelect = (e) => {
    const id = e?.detail?.pack_id;
    if (typeof id !== "string") return;
    activePackId = id;
    launcher.dataset.packActive = String(id === PACK_ID);
    if (id === PACK_ID) {
      ensurePackLoaded().then(() => {
        if (e?.detail?.open_panel === true) open();
        else if (isOpen) render();
      });
    }
  };

  const onRoleSelect = (e) => {
    const d = e?.detail;
    if (!d || (d.pack_id && d.pack_id !== PACK_ID)) return;
    if (typeof d.rig_id === "string" && d.rig_id) state.selected_rig_id = d.rig_id;
    if (typeof d.role_id === "string" && d.role_id && d.role_id !== state.role_id) {
      ensurePackLoaded().then(() => selectRole(d.role_id));
    } else if (isOpen) {
      render();
    }
  };

  const onDecisionReceipt = (e) => {
    const d = e?.detail;
    if (!d || d.pack_id !== PACK_ID) return;
    for (const [k, timer] of pendingTimers.entries()) {
      if (k.startsWith(`${d.scenario_id}:`) && k.endsWith(`:${d.choice_id}`)) {
        clearTimeout(timer);
        pendingTimers.delete(k);
      }
    }
    applyReceipt(d);
  };

  const onActivityState = (e) => {
    const d = e?.detail;
    if (!d || d.pack_id !== PACK_ID) return;
    activePackId = PACK_ID;
    launcher.dataset.packActive = "true";
    if (typeof d.active_scenario === "string" && d.active_scenario) {
      activeScenarioId = d.active_scenario;
    }
    if (typeof d.toast === "string" && d.toast) {
      stationNotice = d.toast;
    } else if (typeof d.objective === "string" && d.objective) {
      stationNotice = d.objective;
    }
    if (isOpen) render();
  };

  const onCampDeployToggle = (e) => {
    const d = e?.detail;
    if (!d) return;
    if (typeof d.blocked_reason === "string" && d.blocked_reason) {
      stationNotice = d.blocked_reason;
    } else if (d.deployed === true) {
      stationNotice = d.bay_id
        ? `Camp deployed at ${d.bay_id} ($15/night concession bay active).`
        : "Camp deployed (awning, solar & stabilisers active).";
    } else if (d.deployed === false) {
      stationNotice = "Camp packed for driving.";
    }
    if (isOpen) render();
  };

  launcher.addEventListener("click", toggle);
  panel.addEventListener("click", onPanelClick);
  panel.addEventListener("change", onPanelChange);
  panel.addEventListener("keydown", onPanelKeyDown);
  document.addEventListener("keydown", onDocumentKeyDown);
  window.addEventListener("webizen:pack-select", onPackSelect);
  window.addEventListener("webizen:role-select", onRoleSelect);
  window.addEventListener("webizen:decision-receipt", onDecisionReceipt);
  window.addEventListener("webizen:activity-state", onActivityState);
  window.addEventListener("webizen:camp-deploy-toggle", onCampDeployToggle);

  activeUiHandle = {
    open,
    close,
    toggle,
    selectRole,
    selectRig,
    resetState,
    getState: () => structuredClone(state),
    destroy() {
      destroyed = true;
      for (const timer of pendingTimers.values()) clearTimeout(timer);
      pendingTimers.clear();
      launcher.removeEventListener("click", toggle);
      panel.removeEventListener("click", onPanelClick);
      panel.removeEventListener("change", onPanelChange);
      panel.removeEventListener("keydown", onPanelKeyDown);
      document.removeEventListener("keydown", onDocumentKeyDown);
      window.removeEventListener("webizen:pack-select", onPackSelect);
      window.removeEventListener("webizen:role-select", onRoleSelect);
      window.removeEventListener("webizen:decision-receipt", onDecisionReceipt);
      window.removeEventListener("webizen:activity-state", onActivityState);
      window.removeEventListener("webizen:camp-deploy-toggle", onCampDeployToggle);
      launcher.remove();
      panel.remove();
      activeUiHandle = null;
    },
  };

  return activeUiHandle;
}

if (
  typeof window !== "undefined" &&
  typeof document !== "undefined" &&
  !window.__WEBIZEN_DISABLE_AUTO_CIVICS_UI
) {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initCivicsDecisionUI(), { once: true });
  } else {
    initCivicsDecisionUI();
  }
}
