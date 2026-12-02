/*
 * Webizen Open-World — Pack Switcher (P), Binoculars/Scanner (B),
 * QualiaDB Live Workbench (Q), and Local Private OPFS Field Journal (J) (`OW-08B`)
 *
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 * Privacy: 100% local private browser storage (OPFS with localStorage fallback). Zero cloud telemetry.
 */

const JOURNAL_FILENAME = "webizen-open-world-journal.json";
const JOURNAL_LS_KEY = "webizen.open-world.journal.v1";
const WORLD_TILES_URL = "/data/ewm/world-tiles.json";
const SPECIES_CATALOG_URL = "/data/ewm/species-catalog.ttl";
const PACKS_INDEX_URL = "/data/ewm/packs-index.json";
const PUB_TRIPLES_URLS = ["/publication/triples.json", "/publication/generated/triples.json"];

const BUILTIN_PACKS = [
  {
    id: "civics-welfare",
    title: "Civics.au Welfare",
    category: "civics-welfare",
    summary:
      "Dignified, non-violent community housing, mutual-aid ground bays, and council budget pathways with separated Person, Community, and Project ledgers.",
    manifestUrl: "/data/ewm/packs/civics-welfare/pack.json",
    not_real_world_advice_notice:
      "Fictional civics scenario — not real-world financial, legal, medical, or service-eligibility advice.",
  },
  {
    id: "qualiadb-showcase",
    title: "QualiaDB Ecosystem Showcase",
    category: "qualiadb-showcase",
    summary:
      "Four interactive technical field stations: Live SPARQL/GeoSPARQL, SHACL & Deontic Sandbox, Off-Grid Solar/Thermal Twin, and Holographic .10d v2 Inspector.",
    manifestUrl: "/data/ewm/packs/qualiadb-showcase/pack.json",
    not_real_world_advice_notice:
      "Fictional technical & civic-commons showcase scenario — not real-world financial, legal, medical, engineering certification, or service-eligibility advice.",
  },
  {
    id: "ecopunk-biosphere",
    title: "Ecopunk Biosphere & Catchments",
    category: "ecopunk-biosphere",
    summary:
      "Peaceful camper relocation to Cotter Bend, 5-station binocular ecological survey over real intenteco taxa, and wildlife-yielding eco-driving.",
    manifestUrl: "/data/ewm/packs/ecopunk-biosphere/pack.json",
    not_real_world_advice_notice:
      "Fictional ecological touring & biosphere survey scenario — not real-world ecological management, park regulation, driving instruction, or legal advice.",
  },
  {
    id: "free-roam",
    title: "Free Roam",
    category: "free-roam",
    summary:
      "Unscripted open-world exploration across Woodland Field Studio, Community Grounds, Cotter Bend, and Stromlo Gateway with Binoculars (B) and Journal (J).",
    manifestUrl: null,
    not_real_world_advice_notice:
      "Open-world exploration mode — fictional digital twin terrain and authored ecological placements.",
    roles: [
      {
        id: "free-roam-visitor",
        label: "Open-World Explorer",
        perspective: "visitor",
        starting_summary: "Explores roads, trails, campsites, and catchment habitats freely.",
        default_rig_id: "passat-b7-jayco",
      },
    ],
    stations: [],
    scenarios: [],
  },
];

const FALLBACK_SPECIES = [
  {
    taxon_id: "did:q42:taxon:eucalyptus-camaldulensis",
    slug: "eucalyptus-camaldulensis",
    scientific_name: "Eucalyptus camaldulensis Dehnh.",
    common_name: "River Red Gum",
    kingdom: "flora",
    ecological_zone: "Riverine floodplains & riparian corridors (Murray-Darling / SE Australia)",
    canonical_url: "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d",
    rhizosphere_url: "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-rhizosphere-627781f923b6.10d",
    aboveground_url: "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-aboveground_lod1-6d72dadb5d17.10d",
    taxon_q42: "/intenteco/eucalyptus-camaldulensis/dist/taxon.q42",
    enu: [0.0, 16.0],
    station_id: "station-survey-river-gum",
  },
  {
    taxon_id: "did:q42:taxon:ornithorhynchus-anatinus",
    slug: "ornithorhynchus-anatinus",
    scientific_name: "Ornithorhynchus anatinus (Shaw, 1799)",
    common_name: "Platypus",
    kingdom: "fauna",
    ecological_zone: "Freshwater lotic creeks, river pools & riparian earth banks",
    canonical_url: "/intenteco/ornithorhynchus-anatinus/dist/ornithorhynchus-anatinus.10d",
    enu: [-6.0, 18.0],
    station_id: "station-survey-river-gum",
  },
  {
    taxon_id: "did:q42:taxon:eucalyptus-melliodora",
    slug: "eucalyptus-melliodora",
    scientific_name: "Eucalyptus melliodora A.Cunn. ex Schauer",
    common_name: "Yellow Box",
    kingdom: "flora",
    ecological_zone: "Grassy box-gum woodlands on tablelands, foothills & western slopes",
    canonical_url: "/intenteco/eucalyptus-melliodora/dist/eucalyptus-melliodora.10d",
    enu: [330.0, 55.1],
    station_id: "station-survey-box-woodland",
  },
  {
    taxon_id: "did:q42:taxon:macropus-giganteus",
    slug: "macropus-giganteus",
    scientific_name: "Macropus giganteus Shaw, 1790",
    common_name: "Eastern Grey Kangaroo",
    kingdom: "fauna",
    ecological_zone: "Grassy open woodlands, riverine plains & subalpine grasslands",
    canonical_url: "/intenteco/macropus-giganteus/dist/macropus-giganteus.10d",
    enu: [315.0, 42.0],
    station_id: "station-survey-box-woodland",
  },
  {
    taxon_id: "did:q42:taxon:vombatus-ursinus",
    slug: "vombatus-ursinus",
    scientific_name: "Vombatus ursinus (Shaw, 1800)",
    common_name: "Bare-Nosed Wombat",
    kingdom: "fauna",
    ecological_zone: "Burrowing temperate sclerophyll forests, coastal heath & subalpine slopes",
    canonical_url: "/intenteco/vombatus-ursinus/dist/vombatus-ursinus.10d",
    enu: [-185.96, -77.41],
    station_id: "station-survey-campground-valley",
  },
  {
    taxon_id: "did:q42:taxon:dicksonia-antarctica",
    slug: "dicksonia-antarctica",
    scientific_name: "Dicksonia antarctica Labill.",
    common_name: "Soft Tree Fern",
    kingdom: "flora",
    ecological_zone: "Cool temperate fern gullies, rainforest understorey & riparian slopes",
    canonical_url: "/intenteco/dicksonia-antarctica/dist/dicksonia-antarctica.10d",
    enu: [-1014.71, 187.27],
    station_id: "station-survey-cotter-confluence",
  },
  {
    taxon_id: "did:q42:taxon:acacia-pycnantha",
    slug: "acacia-pycnantha",
    scientific_name: "Acacia pycnantha Benth.",
    common_name: "Golden Wattle",
    kingdom: "flora",
    ecological_zone: "Open sclerophyll forests, dry ridges & mallee-woodland margins",
    canonical_url: "/intenteco/acacia-pycnantha/dist/acacia-pycnantha.10d",
    enu: [1920.0, 380.0],
    station_id: "station-survey-stromlo-ridge",
  },
];

const SPECIES_ANCHOR_OFFSETS = [
  [0.0, 16.0],
  [330.0, 55.1],
  [-185.9644, -77.4098],
  [-1014.7053, 187.2681],
  [1920.0, 380.0],
  [1524.2293, 461.829],
];

const STYLES = `
#ow-dock{position:fixed;z-index:20;top:134px;left:4%;display:flex;flex-wrap:wrap;gap:6px;pointer-events:auto;max-width:min(480px,92vw)}
#ow-dock .ow-pill{min-height:38px;padding:7px 12px;border-radius:999px;background:#102d28e6;color:#f5eedb;border:1px solid #d5d8b566;font:600 12px/1.2 system-ui,-apple-system,sans-serif;cursor:pointer;backdrop-filter:blur(10px);display:inline-flex;align-items:center;gap:6px;transition:background-color 140ms ease,color 140ms ease,border-color 140ms ease}
#ow-dock .ow-pill:hover{border-color:#ffd484;color:#ffe1a5}
#ow-dock .ow-pill[aria-expanded=true]{background:#c4a15a;color:#17382f;border-color:#f0dfad}
#ow-dock .ow-kbd{font:700 10px/1 ui-monospace,Consolas,monospace;padding:2px 5px;border-radius:4px;background:#ffffff1c;border:1px solid #ffffff2b}
#ow-dock .ow-pill[aria-expanded=true] .ow-kbd{background:#17382f22;border-color:#17382f44}
html.clean-view #ow-dock{display:none!important}
@media(max-width:650px){#ow-dock{top:116px;gap:5px}#ow-dock .ow-pill{padding:6px 10px;font-size:11px;min-height:36px}}
.ow-backdrop{position:fixed;inset:0;z-index:23;background:#07171388;backdrop-filter:blur(4px)}
.ow-backdrop[hidden]{display:none!important}
.ow-modal{position:fixed;z-index:24;top:68px;bottom:68px;left:50%;transform:translateX(-50%);width:min(860px,94vw);background:#102c25f7;color:#f5eedb;border:1px solid #d5d8b566;border-radius:12px;box-shadow:0 24px 64px #04120fcc;display:flex;flex-direction:column;overflow:hidden;font-family:system-ui,-apple-system,sans-serif}
.ow-modal[hidden]{display:none!important}
.ow-modal-head{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:14px 18px;border-bottom:1px solid #d5d8b533;background:#0b211c}
.ow-modal-head h2{margin:0;font:600 19px/1.2 Georgia,serif;color:#fff4d6}
.ow-modal-sub{margin:2px 0 0;font-size:12px;color:#c7d8cd}
.ow-close{min-width:36px;min-height:36px;padding:6px 12px;border-radius:8px;border:1px solid #d5d8b566;background:#173e34;color:#f5eedb;cursor:pointer;font-size:12px;font-weight:600}
.ow-close:hover{border-color:#ffd484;color:#ffe1a5}
.ow-modal-body{padding:16px 18px;overflow:auto;flex:1;display:flex;flex-direction:column;gap:14px}
.ow-notice{padding:10px 12px;border-left:3px solid #c4a15a;background:#173b32;border-radius:4px;font-size:12px;line-height:1.45;color:#efe5c8}
.ow-privacy-badge{display:inline-flex;align-items:center;gap:6px;padding:5px 10px;border-radius:999px;background:#17473a;border:1px solid #8cd8bc55;color:#b8f0d8;font-size:11px;font-weight:600;align-self:flex-start}
.ow-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:12px}
.ow-card{padding:13px;border-radius:10px;background:#16382fdd;border:1px solid #d5d8b53d;display:flex;flex-direction:column;gap:8px}
.ow-card.active{border-color:#c4a15a;box-shadow:0 0 0 1px #c4a15a}
.ow-card h3,.ow-card h4{margin:0;font:600 15px/1.3 Georgia,serif;color:#fff3d2}
.ow-card p{margin:0;font-size:12.5px;line-height:1.45;color:#d6e3da}
.ow-meta{font:11px/1.4 ui-monospace,Consolas,monospace;color:#b8ccc0}
.ow-btn-row{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
.ow-btn{min-height:34px;padding:6px 12px;border-radius:7px;border:1px solid #bbc9ae77;background:#194439;color:#f5eedb;font-size:12px;font-weight:600;cursor:pointer}
.ow-btn:hover{border-color:#ffd484;color:#ffe1a5}
.ow-btn.primary{background:#c4a15a;color:#17382f;border-color:#f0dfad}
.ow-btn.primary:hover{background:#d7b46d;color:#102922}
.ow-btn.warn{background:#5a2b25;border-color:#e5988b;color:#ffe6e1}
.ow-tabs{display:flex;flex-wrap:wrap;gap:6px;border-bottom:1px solid #d5d8b533;padding-bottom:10px}
.ow-tab{padding:7px 12px;border-radius:7px;border:1px solid #bbc9ae44;background:#14362e;color:#d6e3da;font-size:12px;font-weight:600;cursor:pointer}
.ow-tab[aria-selected=true]{background:#c4a15a;color:#17382f;border-color:#f0dfad}
.ow-field{display:flex;flex-direction:column;gap:4px;font-size:12px}
.ow-field input,.ow-field select,.ow-field textarea{padding:8px 10px;border-radius:6px;border:1px solid #9ab0a2;background:#0c221d;color:#f5eedb;font:12.5px/1.4 system-ui,-apple-system,sans-serif}
.ow-table{width:100%;border-collapse:collapse;font-size:11.5px;line-height:1.4}
.ow-table th{text-align:left;padding:7px 8px;background:#0d251f;color:#ead7a3;border-bottom:1px solid #d5d8b544}
.ow-table td{padding:6px 8px;border-bottom:1px solid #d5d8b522;vertical-align:top;overflow-wrap:anywhere}
.ow-scope-tag{display:inline-block;padding:2px 6px;border-radius:4px;font:700 10px/1.2 ui-monospace,Consolas,monospace;text-transform:uppercase;margin-right:4px}
.ow-scope-person{background:#234e63;color:#d4f1ff}
.ow-scope-community{background:#275c43;color:#d2fae4}
.ow-scope-project{background:#524622;color:#ffedb8}
.ow-scope-ecology{background:#1f5732;color:#c9f7d6}
.ow-scope-delayed{background:#4f3859;color:#efd7ff}
.ow-scanner{position:fixed;inset:0;z-index:22;pointer-events:none;display:flex;flex-direction:column;justify-content:space-between;align-items:center;padding:20px}
.ow-scanner[hidden]{display:none!important}
.ow-reticle-ring{position:fixed;inset:0;pointer-events:none;background:radial-gradient(circle at 38% 48%,transparent 18%,transparent 22%,#061411aa 28%),radial-gradient(circle at 62% 48%,transparent 18%,transparent 22%,#061411aa 28%)}
.ow-reticle-cross{position:fixed;left:50%;top:48%;transform:translate(-50%,-50%);width:180px;height:180px;border:1.5px dashed #9ce6cb99;border-radius:50%;pointer-events:none;display:flex;align-items:center;justify-content:center}
.ow-reticle-cross::after{content:"";width:12px;height:12px;border:1.5px solid #ffd484;border-radius:50%}
.ow-scanner-hud{position:fixed;bottom:72px;left:50%;transform:translateX(-50%);width:min(680px,92vw);pointer-events:auto;background:#0e2822ee;border:1px solid #9ce6cb77;border-radius:12px;padding:14px 16px;color:#f5eedb;box-shadow:0 16px 44px #04120faa;backdrop-filter:blur(12px);display:flex;flex-direction:column;gap:10px}
.ow-toast{position:fixed;z-index:28;bottom:24px;right:4%;padding:10px 14px;border-radius:8px;background:#102d28f5;color:#fff4d6;border:1px solid #c4a15a;font:600 12px/1.35 system-ui,-apple-system,sans-serif;box-shadow:0 10px 28px #04120f88}
.ow-toast[hidden]{display:none!important}
@media(prefers-reduced-motion:reduce){#ow-dock .ow-pill{transition:none!important}}
`;

function nowIso() {
  return new Date().toISOString();
}

function makeDefaultJournal() {
  return {
    schema: "webizen.field-journal/v1",
    storage_scope: "local-private-opfs",
    created_at: nowIso(),
    updated_at: nowIso(),
    active_pack_id: "civics-welfare",
    active_role_id: null,
    discovered_places: [],
    scanned_species: [],
    completed_scenarios: [],
    receipts: [],
  };
}

function normalizeJournal(raw) {
  const base = makeDefaultJournal();
  if (!raw || typeof raw !== "object") return base;
  return {
    ...base,
    created_at: typeof raw.created_at === "string" ? raw.created_at : base.created_at,
    updated_at: typeof raw.updated_at === "string" ? raw.updated_at : base.updated_at,
    active_pack_id: typeof raw.active_pack_id === "string" ? raw.active_pack_id : base.active_pack_id,
    active_role_id: typeof raw.active_role_id === "string" ? raw.active_role_id : null,
    discovered_places: Array.isArray(raw.discovered_places) ? raw.discovered_places : [],
    scanned_species: Array.isArray(raw.scanned_species) ? raw.scanned_species : [],
    completed_scenarios: Array.isArray(raw.completed_scenarios) ? raw.completed_scenarios : [],
    receipts: Array.isArray(raw.receipts) ? raw.receipts : [],
  };
}

async function readJournalFromStorage() {
  try {
    if (typeof navigator !== "undefined" && navigator.storage?.getDirectory) {
      const root = await navigator.storage.getDirectory();
      const handle = await root.getFileHandle(JOURNAL_FILENAME, { create: false });
      const file = await handle.getFile();
      const text = await file.text();
      if (text.trim()) return { journal: normalizeJournal(JSON.parse(text)), backend: "opfs" };
    }
  } catch {
    // Fallback to localStorage below
  }
  try {
    if (typeof localStorage !== "undefined") {
      const text = localStorage.getItem(JOURNAL_LS_KEY);
      if (text) return { journal: normalizeJournal(JSON.parse(text)), backend: "localStorage" };
    }
  } catch {
    // Ignore storage read failure
  }
  const backend =
    typeof navigator !== "undefined" && navigator.storage?.getDirectory ? "opfs" : "localStorage";
  return { journal: makeDefaultJournal(), backend };
}

async function writeJournalToStorage(journal) {
  journal.updated_at = nowIso();
  const payload = JSON.stringify(journal, null, 2);
  let backend = "memory";
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(JOURNAL_LS_KEY, payload);
      backend = "localStorage";
    }
  } catch {
    // Ignore quota/security issues
  }
  try {
    if (typeof navigator !== "undefined" && navigator.storage?.getDirectory) {
      const root = await navigator.storage.getDirectory();
      const handle = await root.getFileHandle(JOURNAL_FILENAME, { create: true });
      const writable = await handle.createWritable();
      await writable.write(payload);
      await writable.close();
      backend = "opfs";
    }
  } catch {
    // Keep localStorage persistence when OPFS writable fails
  }
  return backend;
}

function getVehiclePos() {
  const v = typeof window !== "undefined" ? window.__webizenVehicleState : null;
  if (!v || !Number.isFinite(v.x) || !Number.isFinite(v.z)) {
    return { x: 0, z: 0, y: 0, speed_kmh: 0, solar_watts: 0, battery_pct: 84, coolant_temp_c: 26, available: false };
  }
  return {
    x: v.x,
    z: v.z,
    y: Number.isFinite(v.y) ? v.y : 0,
    speed_kmh: Number.isFinite(v.speed_kmh) ? v.speed_kmh : 0,
    solar_watts: Number.isFinite(v.solar_watts) ? v.solar_watts : 0,
    battery_pct: Number.isFinite(v.battery_pct) ? v.battery_pct : 84,
    coolant_temp_c: Number.isFinite(v.coolant_temp_c) ? v.coolant_temp_c : 26,
    surface: typeof v.surface === "string" ? v.surface : "bitumen",
    hitched: Boolean(v.hitched),
    camp_deployed: Boolean(v.camp_deployed),
    available: true,
  };
}

function bearingLabel(dx, dz) {
  // ENU: +X = East, +Z = South, -Z = North
  const deg = ((Math.atan2(dx, -dz) * 180) / Math.PI + 360) % 360;
  const dirs = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
  return dirs[Math.round(deg / 45) % 8];
}

function parseSpeciesCatalogTtl(ttlText) {
  const blocks = ttlText.split(/\n(?=<did:q42:taxon:)/);
  const items = [];
  for (let i = 1; i < blocks.length; i += 1) {
    const b = blocks[i];
    const iriMatch = /^<(did:q42:taxon:[^>]+)>/.exec(b);
    if (!iriMatch) continue;
    const taxon_id = iriMatch[1];
    const slugMatch = /ewm:slug\s+"([^"]+)"/.exec(b);
    const sciMatch = /dwc:scientificName\s+"([^"]+)"/.exec(b);
    const verMatch = /dwc:vernacularName\s+"([^"]+)"/.exec(b);
    const kgMatch = /ewm:kingdom\s+"([^"]+)"/.exec(b);
    const ezMatch = /ewm:ecologicalZone\s+"([^"]+)"/.exec(b);
    const canMatch = /ewm:canonicalUrl\s+"([^"]+)"/.exec(b);
    const q42Match = /ewm:sidecarTaxonQ42\s+"([^"]+)"/.exec(b);
    const rhizoMatch = /ewm:tier\s+"rhizosphere"[\s\S]*?ewm:url\s+"([^"]+)"/.exec(b);
    const aboveMatch = /ewm:tier\s+"aboveground_lod1"[\s\S]*?ewm:url\s+"([^"]+)"/.exec(b);

    const idx = items.length;
    const anchor = SPECIES_ANCHOR_OFFSETS[idx % SPECIES_ANCHOR_OFFSETS.length];
    const angle = (idx * 2.39996) % (Math.PI * 2);
    const radial = 6 + (idx % 5) * 4.5;
    items.push({
      taxon_id,
      slug: slugMatch ? slugMatch[1] : taxon_id.split(":").pop(),
      scientific_name: sciMatch ? sciMatch[1] : taxon_id,
      common_name: verMatch ? verMatch[1] : taxon_id,
      kingdom: kgMatch ? kgMatch[1] : "flora",
      ecological_zone: ezMatch ? ezMatch[1] : "SE Australian catchment",
      canonical_url: canMatch ? canMatch[1] : "",
      taxon_q42: q42Match ? q42Match[1] : "",
      rhizosphere_url: rhizoMatch ? rhizoMatch[1] : "",
      aboveground_url: aboveMatch ? aboveMatch[1] : "",
      enu: [
        Math.round((anchor[0] + Math.cos(angle) * radial) * 100) / 100,
        Math.round((anchor[1] + Math.sin(angle) * radial) * 100) / 100,
      ],
    });
  }
  return items;
}

function buildWorldTileTriples(wt) {
  if (!wt || !Array.isArray(wt.tiles)) return [];
  const rows = [];
  for (const sp of wt.spawns || []) {
    rows.push([`spawn:${sp.id}`, "rdf:type", "wt:Spawn"]);
    rows.push([`spawn:${sp.id}`, "rdfs:label", sp.label]);
    rows.push([`spawn:${sp.id}`, "rel:enu", `[${sp.position_enu_m[0]}, ${sp.position_enu_m[1]}]`]);
  }
  for (const t of wt.tiles) {
    const subj = `tile:${t.tile_id}`;
    rows.push([subj, "rdf:type", "wt:TerrainTile"]);
    rows.push([subj, "rdfs:label", t.label]);
    rows.push([subj, "rel:originEnuM", `[${t.origin_enu_m[0]}, ${t.origin_enu_m[1]}]`]);
    if (t.heightfield) {
      rows.push([subj, "rel:minElevM", String(t.heightfield.min_elev_m)]);
      rows.push([subj, "rel:maxElevM", String(t.heightfield.max_elev_m)]);
      rows.push([subj, "rel:heightfieldSha256", t.heightfield.sha256]);
    }
    for (const r of t.roads || []) {
      rows.push([subj, "rel:hasRoadSegment", `road:${r.id}`]);
      rows.push([`road:${r.id}`, "rdfs:label", r.name]);
      rows.push([`road:${r.id}`, "rel:surface", r.surface]);
      rows.push([`road:${r.id}`, "rel:caravanSuitable", String(Boolean(r.caravan_suitable))]);
      rows.push([`road:${r.id}`, "rel:speedLimitKmh", String(r.speed_limit_kmh)]);
    }
    for (const sc of t.scenery || []) {
      rows.push([subj, "rel:hasScenery10d", sc.url]);
      rows.push([`scenery:${sc.id}`, "rel:sha256", sc.sha256]);
    }
  }
  return rows;
}

function evaluateShaclAgreementClient({
  natural_person_consent,
  separated_ledgers,
  permissive_commons_attr,
  contains_morality_score,
}) {
  if (contains_morality_score) {
    return {
      verdict: "refused",
      logic_gates: ["deontic", "shacl", "paraconsistent"],
      why: "Deontic prohibition triggered: ewm:moralityScore / human-worth scoring is strictly forbidden.",
    };
  }
  if (!natural_person_consent) {
    return {
      verdict: "refused",
      logic_gates: ["shacl"],
      why: "SHACL violation: explicit natural-person consent flag is required.",
    };
  }
  if (!separated_ledgers) {
    return {
      verdict: "held",
      logic_gates: ["linear-budget", "shacl"],
      why: "Linear-budget guard: Person, Community, and Project ledgers must remain separate.",
    };
  }
  if (!permissive_commons_attr) {
    return {
      verdict: "held",
      logic_gates: ["shacl"],
      why: "SHACL notice: Permissive Commons attribution metadata is missing.",
    };
  }
  return {
    verdict: "accepted",
    logic_gates: ["shacl", "deontic", "linear-budget"],
    why: "Accepted: CommunityAgreementShape, separated ledgers, and human-dignity guard all passed.",
  };
}

function simulateSolarTwinClient({ irradiance, ratedWatts, ambientC, loadWatts, socPct, batteryWh = 2400 }) {
  const irr = Math.min(1200, Math.max(0, irradiance));
  const cellTempC = ambientC + (irr / 1000) * 24;
  const tempDerate = 1 - Math.max(0, cellTempC - 25) * 0.004;
  const solarWatts = Math.min(ratedWatts * 1.05, Math.max(0, ratedWatts * (irr / 1000) * tempDerate));
  const netWatts = solarWatts - Math.max(0, loadWatts);
  const inverterTempC = ambientC + Math.abs(netWatts) * 0.032;
  const thermalDerate = inverterTempC > 52;
  const hoursToBound =
    netWatts > 1
      ? ((100 - socPct) / 100) * (batteryWh / netWatts)
      : netWatts < -1
        ? (socPct / 100) * (batteryWh / Math.abs(netWatts))
        : Infinity;
  return {
    cellTempC: Math.round(cellTempC * 10) / 10,
    solarWatts: Math.round(solarWatts * 10) / 10,
    netWatts: Math.round(netWatts * 10) / 10,
    inverterTempC: Math.round(inverterTempC * 10) / 10,
    thermalDerate,
    hoursToBound: Number.isFinite(hoursToBound) ? Math.round(hoursToBound * 10) / 10 : null,
  };
}

let activeController = null;

export function initOpenWorldJournalUI(options = {}) {
  if (typeof document === "undefined" || typeof window === "undefined") {
    return null;
  }
  if (activeController && !options.forceReinit) {
    return activeController;
  }
  if (activeController && options.forceReinit) {
    activeController.destroy();
  }

  const mountParent = options.mountParent || document.body;
  if (!mountParent) return null;

  const state = {
    packs: [...BUILTIN_PACKS],
    packManifests: new Map(),
    activePackId: "civics-welfare",
    activeRoleId: null,
    activeScenarioNode: new Map(),
    activeOverlay: null, // 'pack' | 'scanner' | 'workbench' | 'journal' | null
    workbenchTab: "sparql",
    journal: makeDefaultJournal(),
    storageBackend: "opfs",
    speciesCatalog: [...FALLBACK_SPECIES],
    speciesLoaded: false,
    worldTiles: null,
    pubTriples: [],
    clearArmed: false,
    lastFocusEl: null,
    toastTimer: null,
  };

  // Ensure style tag once
  let styleEl = document.getElementById("ow-journal-ui-styles");
  if (!styleEl) {
    styleEl = document.createElement("style");
    styleEl.id = "ow-journal-ui-styles";
    styleEl.textContent = STYLES;
    document.head.appendChild(styleEl);
  }

  // Root container
  const root = document.createElement("div");
  root.id = "ow-journal-ui-root";

  const dock = document.createElement("nav");
  dock.id = "ow-dock";
  dock.setAttribute("aria-label", "Open-world overlays");
  dock.innerHTML = `
    <button type="button" class="ow-pill" data-ow-open="pack" aria-expanded="false">Packs <span class="ow-kbd">P</span></button>
    <button type="button" class="ow-pill" data-ow-open="scanner" aria-expanded="false">Scan <span class="ow-kbd">B</span></button>
    <button type="button" class="ow-pill" data-ow-open="workbench" aria-expanded="false">QualiaDB <span class="ow-kbd">Q</span></button>
    <button type="button" class="ow-pill" data-ow-open="journal" aria-expanded="false">Journal <span class="ow-kbd">J</span></button>
  `;

  const backdrop = document.createElement("div");
  backdrop.className = "ow-backdrop";
  backdrop.hidden = true;

  const modal = document.createElement("section");
  modal.className = "ow-modal";
  modal.hidden = true;
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-modal", "true");
  modal.setAttribute("aria-labelledby", "ow-modal-title");
  modal.innerHTML = `
    <header class="ow-modal-head">
      <div>
        <h2 id="ow-modal-title" tabindex="-1">Open World</h2>
        <p id="ow-modal-sub" class="ow-modal-sub"></p>
      </div>
      <button type="button" class="ow-close" aria-label="Close overlay (Esc)">Close (Esc)</button>
    </header>
    <div id="ow-modal-body" class="ow-modal-body"></div>
  `;

  const scanner = document.createElement("section");
  scanner.className = "ow-scanner";
  scanner.hidden = true;
  scanner.setAttribute("role", "region");
  scanner.setAttribute("aria-label", "Binoculars and ecological semantic scanner");
  scanner.innerHTML = `
    <div class="ow-reticle-ring" aria-hidden="true"></div>
    <div class="ow-reticle-cross" aria-hidden="true"></div>
    <div class="ow-scanner-hud"></div>
  `;

  const toast = document.createElement("div");
  toast.className = "ow-toast";
  toast.hidden = true;
  toast.setAttribute("role", "status");
  toast.setAttribute("aria-live", "polite");

  root.append(dock, backdrop, modal, scanner, toast);
  mountParent.appendChild(root);

  const elTitle = modal.querySelector("#ow-modal-title");
  const elSub = modal.querySelector("#ow-modal-sub");
  const elBody = modal.querySelector("#ow-modal-body");
  const elClose = modal.querySelector(".ow-close");
  const elScannerHud = scanner.querySelector(".ow-scanner-hud");

  function showToast(msg) {
    toast.textContent = msg;
    toast.hidden = false;
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => {
      toast.hidden = true;
    }, 4200);
  }

  function dispatch(name, detail) {
    window.dispatchEvent(new CustomEvent(name, { detail }));
  }

  function emitJournalUpdate() {
    dispatch("webizen:journal-update", {
      discovered_places: state.journal.discovered_places.map((p) => p.id),
      scanned_species: state.journal.scanned_species.map((s) => s.taxon_id),
      completed_scenarios: state.journal.completed_scenarios.map((c) => c.scenario_id),
      event_count: state.journal.receipts.length,
    });
  }

  async function saveJournal() {
    state.storageBackend = await writeJournalToStorage(state.journal);
    emitJournalUpdate();
  }

  function updateDockButtons() {
    for (const btn of dock.querySelectorAll("[data-ow-open]")) {
      const target = btn.getAttribute("data-ow-open");
      btn.setAttribute("aria-expanded", String(state.activeOverlay === target));
    }
  }

  function closeAll({ restoreFocus = true } = {}) {
    const prev = state.activeOverlay;
    if (!prev) return;
    state.activeOverlay = null;
    state.clearArmed = false;
    backdrop.hidden = true;
    modal.hidden = true;
    scanner.hidden = true;
    updateDockButtons();
    if (prev === "scanner") dispatch("webizen:scanner-toggle", { active: false, target_taxon: null });
    if (prev === "journal") dispatch("webizen:journal-toggle", { open: false });
    if (restoreFocus && state.lastFocusEl && typeof state.lastFocusEl.focus === "function") {
      state.lastFocusEl.focus();
    }
  }

  function openOverlay(name) {
    if (state.activeOverlay === name) {
      closeAll();
      return;
    }
    if (!state.activeOverlay) {
      state.lastFocusEl = document.activeElement;
    }
    const prev = state.activeOverlay;
    state.activeOverlay = name;
    state.clearArmed = false;
    if (prev === "scanner") dispatch("webizen:scanner-toggle", { active: false, target_taxon: null });
    if (prev === "journal") dispatch("webizen:journal-toggle", { open: false });

    if (name === "scanner") {
      backdrop.hidden = true;
      modal.hidden = true;
      scanner.hidden = false;
      renderScanner();
      dispatch("webizen:scanner-toggle", { active: true, target_taxon: null });
    } else {
      scanner.hidden = true;
      backdrop.hidden = false;
      modal.hidden = false;
      if (name === "pack") renderPackSwitcher();
      else if (name === "workbench") renderWorkbench();
      else if (name === "journal") {
        renderJournal();
        dispatch("webizen:journal-toggle", { open: true });
      }
      elTitle.focus();
    }
    updateDockButtons();
  }

  async function ensurePacksDiscovered() {
    try {
      const resp = await fetch(PACKS_INDEX_URL);
      if (!resp.ok) return;
      const data = await resp.json();
      const rows = Array.isArray(data) ? data : Array.isArray(data?.packs) ? data.packs : [];
      for (const item of rows) {
        if (!item?.id || state.packs.some((p) => p.id === item.id)) continue;
        state.packs.push({
          id: item.id,
          title: item.title || item.id,
          category: item.category || "custom",
          summary: item.summary || "Composable semantic world pack.",
          manifestUrl: item.url || `/data/ewm/packs/${item.id}/pack.json`,
          not_real_world_advice_notice:
            item.not_real_world_advice_notice ||
            "Fictional open-world scenario — not real-world financial, legal, medical, or service-eligibility advice.",
        });
      }
    } catch {
      // Optional zero-rebuild discovery index; fallback to built-in packs silently
    }
  }

  async function loadPackManifest(packId) {
    if (state.packManifests.has(packId)) return state.packManifests.get(packId);
    const meta = state.packs.find((p) => p.id === packId);
    if (!meta || !meta.manifestUrl) {
      if (meta) state.packManifests.set(packId, meta);
      return meta || null;
    }
    try {
      const resp = await fetch(meta.manifestUrl);
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const manifest = await resp.json();
      if (manifest.non_violent !== true) throw new Error("Pack non_violent invariant missing");
      state.packManifests.set(packId, manifest);
      return manifest;
    } catch {
      return meta;
    }
  }

  async function ensureSpeciesCatalog() {
    if (state.speciesLoaded) return state.speciesCatalog;
    state.speciesLoaded = true;
    try {
      const resp = await fetch(SPECIES_CATALOG_URL);
      if (!resp.ok) return state.speciesCatalog;
      const ttl = await resp.text();
      const parsed = parseSpeciesCatalogTtl(ttl);
      if (parsed.length > 0) state.speciesCatalog = parsed;
    } catch {
      // Retain built-in fallback catalog
    }
    return state.speciesCatalog;
  }

  async function ensureWorldTiles() {
    if (state.worldTiles) return state.worldTiles;
    try {
      const resp = await fetch(WORLD_TILES_URL);
      if (resp.ok) state.worldTiles = await resp.json();
    } catch {
      // Ignore offline fetch failure
    }
    return state.worldTiles;
  }

  async function ensurePubTriples() {
    if (state.pubTriples.length > 0) return state.pubTriples;
    for (const url of PUB_TRIPLES_URLS) {
      try {
        const resp = await fetch(url);
        if (!resp.ok) continue;
        const data = await resp.json();
        if (Array.isArray(data)) {
          state.pubTriples = data;
          return state.pubTriples;
        }
      } catch {
        // Try next triples URL
      }
    }
    return state.pubTriples;
  }

  async function selectPack(packId, { emitEvent = true } = {}) {
    state.activePackId = packId;
    state.journal.active_pack_id = packId;
    const manifest = await loadPackManifest(packId);
    if (manifest?.roles?.length && !manifest.roles.some((r) => r.id === state.activeRoleId)) {
      state.activeRoleId = manifest.roles[0].id;
      state.journal.active_role_id = state.activeRoleId;
    }
    await saveJournal();
    if (emitEvent) {
      dispatch("webizen:pack-select", { pack_id: packId });
    }
    if (manifest?.entry_spawn) {
      recordPlaceDiscovery({
        id: manifest.entry_spawn,
        title: `${manifest.title || packId} (${manifest.entry_spawn})`,
        enu: [0, 0],
      });
    }
    showToast(`Pack active: ${manifest?.title || packId}`);
    if (state.activeOverlay === "pack") renderPackSwitcher();
    if (state.activeOverlay === "scanner") renderScanner();
  }

  function recordPlaceDiscovery(place) {
    if (!place?.id) return;
    if (!state.journal.discovered_places.some((p) => p.id === place.id)) {
      state.journal.discovered_places.push({
        id: place.id,
        title: place.title || place.id,
        enu: Array.isArray(place.enu) ? place.enu : [0, 0],
        discovered_at: nowIso(),
      });
      void saveJournal();
    }
  }

  function recordSpeciesObservation(item) {
    if (!item?.taxon_id) return;
    const existing = state.journal.scanned_species.find((s) => s.taxon_id === item.taxon_id);
    if (!existing) {
      state.journal.scanned_species.push({
        taxon_id: item.taxon_id,
        scientific_name: item.scientific_name,
        common_name: item.common_name,
        ecological_zone: item.ecological_zone || "",
        station_id: item.station_id || null,
        logged_at: nowIso(),
      });
    }
    dispatch("webizen:species-discovered", {
      taxon_id: item.taxon_id,
      scientific_name: item.scientific_name,
      common_name: item.common_name,
    });
    void saveJournal();
    showToast(`Logged observation: ${item.common_name} (${item.scientific_name})`);
    if (state.activeOverlay === "scanner") renderScanner();
  }

  function appendReceipt(receipt) {
    const seq = state.journal.receipts.length + 1;
    const entry = {
      seq: Number.isFinite(receipt.seq) ? receipt.seq : seq,
      timestamp: receipt.timestamp || nowIso(),
      pack_id: receipt.pack_id || state.activePackId,
      scenario_id: receipt.scenario_id || "workbench",
      choice_id: receipt.choice_id || "action",
      verdict: receipt.verdict || "accepted",
      logic_gates: Array.isArray(receipt.logic_gates) ? receipt.logic_gates : ["n3"],
      why: receipt.why || "",
      effects: Array.isArray(receipt.effects) ? receipt.effects : [],
      ledgers: receipt.ledgers || null,
    };
    state.journal.receipts.push(entry);
    void saveJournal();
    return entry;
  }

  function completeScenario(packId, scenarioId, title) {
    if (!state.journal.completed_scenarios.some((c) => c.pack_id === packId && c.scenario_id === scenarioId)) {
      state.journal.completed_scenarios.push({
        pack_id: packId,
        scenario_id: scenarioId,
        title: title || scenarioId,
        completed_at: nowIso(),
      });
      void saveJournal();
    }
  }

  function renderEffectsTags(effects) {
    const wrap = document.createElement("div");
    wrap.style.display = "flex";
    wrap.style.flexDirection = "column";
    wrap.style.gap = "4px";
    for (const ef of effects || []) {
      const row = document.createElement("div");
      row.style.fontSize = "12px";
      const tag = document.createElement("span");
      tag.className = `ow-scope-tag ow-scope-${ef.scope || "project"}`;
      tag.textContent = `${ef.scope || "project"} · ${ef.certainty || "known"}`;
      row.append(tag, document.createTextNode(ef.summary || ""));
      wrap.appendChild(row);
    }
    return wrap;
  }

  async function renderPackSwitcher() {
    elTitle.textContent = "Semantic World Pack & Role Switcher";
    elSub.textContent = `Active pack: ${state.activePackId} · One Open World, Many Semantically-Definable Packs`;
    elBody.replaceChildren();

    await ensurePacksDiscovered();
    const activeManifest = await loadPackManifest(state.activePackId);

    const grid = document.createElement("div");
    grid.className = "ow-grid";
    for (const p of state.packs) {
      const card = document.createElement("article");
      card.className = `ow-card${p.id === state.activePackId ? " active" : ""}`;
      const h3 = document.createElement("h3");
      h3.textContent = p.title;
      const meta = document.createElement("div");
      meta.className = "ow-meta";
      meta.textContent = `${p.id} · category: ${p.category}`;
      const desc = document.createElement("p");
      desc.textContent = p.summary;
      const btnRow = document.createElement("div");
      btnRow.className = "ow-btn-row";
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = p.id === state.activePackId ? "ow-btn primary" : "ow-btn";
      btn.textContent = p.id === state.activePackId ? "Active Pack" : "Activate Pack";
      btn.onclick = () => selectPack(p.id);
      btnRow.appendChild(btn);
      card.append(h3, meta, desc, btnRow);
      grid.appendChild(card);
    }
    elBody.appendChild(grid);

    if (activeManifest?.not_real_world_advice_notice) {
      const notice = document.createElement("p");
      notice.className = "ow-notice";
      notice.textContent = activeManifest.not_real_world_advice_notice;
      elBody.appendChild(notice);
    }

    if (Array.isArray(activeManifest?.roles) && activeManifest.roles.length > 0) {
      const roleCard = document.createElement("section");
      roleCard.className = "ow-card";
      const h4 = document.createElement("h4");
      h4.textContent = "Select Perspective / Role";
      const row = document.createElement("div");
      row.className = "ow-btn-row";
      for (const role of activeManifest.roles) {
        const rb = document.createElement("button");
        rb.type = "button";
        rb.className = role.id === state.activeRoleId ? "ow-btn primary" : "ow-btn";
        rb.textContent = `${role.label} (${role.perspective})`;
        rb.onclick = () => {
          state.activeRoleId = role.id;
          state.journal.active_role_id = role.id;
          dispatch("webizen:role-select", {
            pack_id: state.activePackId,
            role_id: role.id,
            perspective: role.perspective,
            rig_id: role.default_rig_id,
          });
          void saveJournal();
          showToast(`Role selected: ${role.label}`);
          renderPackSwitcher();
        };
        row.appendChild(rb);
      }
      const selectedRole = activeManifest.roles.find((r) => r.id === state.activeRoleId) || activeManifest.roles[0];
      const summary = document.createElement("p");
      summary.textContent = selectedRole.starting_summary || "";
      roleCard.append(h4, row, summary);
      elBody.appendChild(roleCard);
    }

    if (Array.isArray(activeManifest?.stations) && activeManifest.stations.length > 0) {
      const stnSection = document.createElement("section");
      stnSection.className = "ow-card";
      const h4 = document.createElement("h4");
      h4.textContent = `Field Stations (${activeManifest.stations.length})`;
      stnSection.appendChild(h4);

      const pos = getVehiclePos();
      const list = document.createElement("div");
      list.className = "ow-grid";
      for (const stn of activeManifest.stations) {
        const dist = Math.round(Math.hypot(pos.x - stn.position_enu_m[0], pos.z - stn.position_enu_m[1]));
        const sc = document.createElement("div");
        sc.className = "ow-card";
        const sh = document.createElement("h4");
        sh.textContent = stn.title;
        const sm = document.createElement("div");
        sm.className = "ow-meta";
        sm.textContent = `${stn.kind} · ENU [${stn.position_enu_m[0]}, ${stn.position_enu_m[1]}] · ${dist} m ${bearingLabel(stn.position_enu_m[0] - pos.x, stn.position_enu_m[1] - pos.z)}`;
        const acts = document.createElement("div");
        acts.className = "ow-btn-row";
        const wpBtn = document.createElement("button");
        wpBtn.type = "button";
        wpBtn.className = "ow-btn";
        wpBtn.textContent = "Set GPS Waypoint";
        wpBtn.onclick = () => {
          dispatch("webizen:waypoint-set", {
            id: stn.id,
            label: stn.title,
            enu: stn.position_enu_m,
            distance_m: dist,
          });
          recordPlaceDiscovery({ id: stn.id, title: stn.title, enu: stn.position_enu_m });
          showToast(`Waypoint set: ${stn.title}`);
        };
        acts.appendChild(wpBtn);
        sc.append(sh, sm, acts);
        list.appendChild(sc);
      }
      stnSection.appendChild(list);
      elBody.appendChild(stnSection);
    }

    if (Array.isArray(activeManifest?.scenarios) && activeManifest.scenarios.length > 0) {
      const scenSection = document.createElement("section");
      scenSection.className = "ow-card";
      const h4 = document.createElement("h4");
      h4.textContent = `Interactive Scenarios (${activeManifest.scenarios.length})`;
      scenSection.appendChild(h4);

      for (const sc of activeManifest.scenarios) {
        const key = `${activeManifest.id}:${sc.id}`;
        const curNodeId = state.activeScenarioNode.get(key) || sc.start_node_id;
        const node = sc.nodes.find((n) => n.id === curNodeId) || sc.nodes[0];

        const box = document.createElement("div");
        box.className = "ow-card";
        const sh = document.createElement("h4");
        sh.textContent = `${sc.title} (${sc.mode})`;
        const sp = document.createElement("p");
        sp.textContent = node.prompt;
        box.append(sh, sp);
        if (node.completion_text) {
          const ct = document.createElement("div");
          ct.className = "ow-meta";
          ct.textContent = node.completion_text;
          box.appendChild(ct);
        }

        const cRow = document.createElement("div");
        cRow.className = "ow-btn-row";
        for (const ch of node.choices || []) {
          const cb = document.createElement("button");
          cb.type = "button";
          cb.className = "ow-btn primary";
          cb.textContent = ch.label;
          cb.onclick = () => {
            dispatch("webizen:decision-propose", {
              pack_id: activeManifest.id,
              scenario_id: sc.id,
              node_id: node.id,
              choice_id: ch.id,
              action_iri: ch.action_iri,
            });
            const hasInvalidSample = ch.id.includes("invalid");
            const receipt = appendReceipt({
              pack_id: activeManifest.id,
              scenario_id: sc.id,
              choice_id: ch.id,
              verdict: hasInvalidSample ? "refused" : "accepted",
              logic_gates: ch.logic_gates,
              why: ch.effects?.[0]?.summary || ch.label,
              effects: ch.effects,
              ledgers: null,
            });
            dispatch("webizen:decision-receipt", receipt);
            if (ch.next_node_id) {
              state.activeScenarioNode.set(key, ch.next_node_id);
            } else {
              completeScenario(activeManifest.id, sc.id, sc.title);
              state.activeScenarioNode.set(key, sc.start_node_id);
            }
            showToast(`Receipt #${receipt.seq} (${receipt.verdict}) saved to Journal`);
            renderPackSwitcher();
          };
          cRow.appendChild(cb);
        }
        box.appendChild(cRow);
        if (node.choices?.[0]?.effects) {
          box.appendChild(renderEffectsTags(node.choices[0].effects));
        }
        scenSection.appendChild(box);
      }
      elBody.appendChild(scenSection);
    }
  }

  async function renderScanner() {
    const pos = getVehiclePos();
    const species = await ensureSpeciesCatalog();
    const manifest = await loadPackManifest(state.activePackId);

    const nearbySpecies = species
      .map((sp) => {
        const dx = sp.enu[0] - pos.x;
        const dz = sp.enu[1] - pos.z;
        return { ...sp, dist_m: Math.round(Math.hypot(dx, dz)), bearing: bearingLabel(dx, dz) };
      })
      .sort((a, b) => a.dist_m - b.dist_m)
      .slice(0, 6);

    const nearbyStations = (manifest?.stations || [])
      .map((st) => {
        const dx = st.position_enu_m[0] - pos.x;
        const dz = st.position_enu_m[1] - pos.z;
        return { ...st, dist_m: Math.round(Math.hypot(dx, dz)), bearing: bearingLabel(dx, dz) };
      })
      .sort((a, b) => a.dist_m - b.dist_m)
      .slice(0, 3);

    const primary = nearbySpecies[0];
    const alreadyLogged = primary && state.journal.scanned_species.some((s) => s.taxon_id === primary.taxon_id);

    elScannerHud.replaceChildren();
    const head = document.createElement("div");
    head.style.display = "flex";
    head.style.justifyContent = "space-between";
    head.style.alignItems = "center";
    head.style.gap = "10px";
    const title = document.createElement("strong");
    title.textContent = `Binoculars & Semantic Scanner · ENU [${Math.round(pos.x)}, ${Math.round(pos.z)}] · ${species.length} catalog taxa`;
    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "ow-close";
    closeBtn.textContent = "Close (Esc)";
    closeBtn.onclick = () => closeAll();
    head.append(title, closeBtn);
    elScannerHud.appendChild(head);

    if (primary) {
      const box = document.createElement("div");
      box.className = "ow-card";
      const h = document.createElement("h4");
      h.textContent = `${primary.common_name} — ${primary.scientific_name}`;
      const m = document.createElement("div");
      m.className = "ow-meta";
      m.textContent = `${primary.taxon_id} · ${primary.kingdom} · ${primary.dist_m} m ${primary.bearing}`;
      const z = document.createElement("p");
      z.textContent = `${primary.ecological_zone}${primary.rhizosphere_url ? ` · Rhizosphere LOD: ${primary.rhizosphere_url}` : ""}`;
      const acts = document.createElement("div");
      acts.className = "ow-btn-row";
      const logBtn = document.createElement("button");
      logBtn.type = "button";
      logBtn.className = "ow-btn primary";
      logBtn.textContent = alreadyLogged ? "Logged in Journal ✓" : "Log Observation";
      logBtn.onclick = () => recordSpeciesObservation(primary);
      acts.appendChild(logBtn);
      box.append(h, m, z, acts);
      elScannerHud.appendChild(box);
    }

    const row = document.createElement("div");
    row.className = "ow-btn-row";
    for (const sp of nearbySpecies.slice(1, 5)) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "ow-btn";
      b.textContent = `Log ${sp.common_name} (${sp.dist_m} m ${sp.bearing})`;
      b.onclick = () => recordSpeciesObservation(sp);
      row.appendChild(b);
    }
    for (const st of nearbyStations) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "ow-btn";
      b.textContent = `Mark Place: ${st.id} (${st.dist_m} m ${st.bearing})`;
      b.onclick = () => {
        recordPlaceDiscovery({ id: st.id, title: st.title, enu: st.position_enu_m });
        showToast(`Place logged: ${st.title}`);
      };
      row.appendChild(b);
    }
    elScannerHud.appendChild(row);
  }

  async function renderWorkbench() {
    elTitle.textContent = "QualiaDB Live Workbench";
    elSub.textContent = `Client-side SPARQL / SHACL / Digital Twin / .10d v2 Inspector · Active Pack: ${state.activePackId}`;
    elBody.replaceChildren();

    const tabs = document.createElement("div");
    tabs.className = "ow-tabs";
    tabs.setAttribute("role", "tablist");
    const defs = [
      ["sparql", "1. Live SPARQL / Triples"],
      ["shacl", "2. SHACL & Deontic Sandbox"],
      ["solar", "3. Solar & Thermal Twin"],
      ["holo", "4. .10d v2 & Floating Origin"],
    ];
    for (const [id, label] of defs) {
      const t = document.createElement("button");
      t.type = "button";
      t.className = "ow-tab";
      t.setAttribute("role", "tab");
      t.setAttribute("aria-selected", String(state.workbenchTab === id));
      t.textContent = label;
      t.onclick = () => {
        state.workbenchTab = id;
        renderWorkbench();
      };
      tabs.appendChild(t);
    }
    elBody.appendChild(tabs);

    if (state.workbenchTab === "sparql") {
      const wt = await ensureWorldTiles();
      const pub = await ensurePubTriples();
      const allTriples = [...buildWorldTileTriples(wt), ...pub];

      const presets = [
        ["All 1 km Terrain Tiles", "wt:TerrainTile"],
        ["Caravan-Suitable Roads", "caravanSuitable"],
        ["World Spawns & ENU", "wt:Spawn"],
        ["Journey Landscape Chapters", "journey/"],
        ["Cotter .10d Scenery", "hasScenery10d"],
      ];

      const pRow = document.createElement("div");
      pRow.className = "ow-btn-row";
      const qField = document.createElement("label");
      qField.className = "ow-field";
      qField.textContent = "Filter triples by subject, predicate, or object (SPARQL pattern substring):";
      const qInput = document.createElement("input");
      qInput.type = "search";
      qInput.value = "wt:TerrainTile";
      qInput.placeholder = "e.g. wt:TerrainTile, caravanSuitable, tile_0_0";
      qField.appendChild(qInput);

      const outMeta = document.createElement("div");
      outMeta.className = "ow-meta";
      const tableWrap = document.createElement("div");

      const runQuery = () => {
        const t0 = performance.now();
        const needle = qInput.value.trim().toLowerCase();
        const matches = needle
          ? allTriples.filter((r) => r.some((cell) => String(cell).toLowerCase().includes(needle)))
          : allTriples;
        const ms = Math.round((performance.now() - t0) * 100) / 100;
        outMeta.textContent = `${matches.length} matching triples (of ${allTriples.length} loaded from world-tiles.json & publication triples) in ${ms} ms`;

        const tbl = document.createElement("table");
        tbl.className = "ow-table";
        tbl.innerHTML = "<thead><tr><th>Subject</th><th>Predicate</th><th>Object</th></tr></thead>";
        const tb = document.createElement("tbody");
        for (const [s, p, o] of matches.slice(0, 60)) {
          const tr = document.createElement("tr");
          for (const v of [s, p, o]) {
            const td = document.createElement("td");
            td.textContent = String(v);
            tr.appendChild(td);
          }
          tb.appendChild(tr);
        }
        tbl.appendChild(tb);
        tableWrap.replaceChildren(tbl);
      };

      for (const [label, pattern] of presets) {
        const pb = document.createElement("button");
        pb.type = "button";
        pb.className = "ow-btn";
        pb.textContent = label;
        pb.onclick = () => {
          qInput.value = pattern;
          runQuery();
        };
        pRow.appendChild(pb);
      }
      const runBtn = document.createElement("button");
      runBtn.type = "button";
      runBtn.className = "ow-btn primary";
      runBtn.textContent = "Run Query";
      runBtn.onclick = runQuery;
      pRow.appendChild(runBtn);

      qInput.oninput = runQuery;
      elBody.append(qField, pRow, outMeta, tableWrap);
      runQuery();
      return;
    }

    if (state.workbenchTab === "shacl") {
      const form = document.createElement("div");
      form.className = "ow-card";
      const stateVars = {
        natural_person_consent: true,
        separated_ledgers: true,
        permissive_commons_attr: true,
        contains_morality_score: false,
      };
      const outBox = document.createElement("div");
      outBox.className = "ow-notice";

      const renderResult = (logReceipt = false) => {
        const res = evaluateShaclAgreementClient(stateVars);
        outBox.textContent = `Verdict: ${res.verdict.toUpperCase()} · Gates: [${res.logic_gates.join(", ")}] · ${res.why}`;
        if (logReceipt) {
          const receipt = appendReceipt({
            pack_id: state.activePackId,
            scenario_id: "workbench-shacl-sandbox",
            choice_id: res.verdict,
            verdict: res.verdict,
            logic_gates: res.logic_gates,
            why: res.why,
            effects: [{ scope: "community", certainty: "known", summary: res.why }],
          });
          dispatch("webizen:decision-receipt", receipt);
          showToast(`SHACL receipt #${receipt.seq} (${receipt.verdict}) logged`);
        }
      };

      const checks = [
        ["natural_person_consent", "Explicit natural-person consent present"],
        ["separated_ledgers", "Person / Community / Project ledgers kept strictly separate"],
        ["permissive_commons_attr", "Permissive Commons attribution (CC BY-NC-ND 4.0) attached"],
        ["contains_morality_score", "Inject forbidden ewm:moralityScore (human-worth score)"],
      ];
      const checkInputs = new Map();
      for (const [key, label] of checks) {
        const lbl = document.createElement("label");
        lbl.style.display = "flex";
        lbl.style.alignItems = "center";
        lbl.style.gap = "8px";
        lbl.style.fontSize = "12.5px";
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = stateVars[key];
        cb.onchange = () => {
          stateVars[key] = cb.checked;
          renderResult(false);
        };
        checkInputs.set(key, cb);
        lbl.append(cb, document.createTextNode(label));
        form.appendChild(lbl);
      }

      const bRow = document.createElement("div");
      bRow.className = "ow-btn-row";
      const validBtn = document.createElement("button");
      validBtn.type = "button";
      validBtn.className = "ow-btn";
      validBtn.textContent = "Load Valid Graph";
      validBtn.onclick = () => {
        stateVars.natural_person_consent = true;
        stateVars.separated_ledgers = true;
        stateVars.permissive_commons_attr = true;
        stateVars.contains_morality_score = false;
        for (const [k, cb] of checkInputs) cb.checked = stateVars[k];
        renderResult(false);
      };
      const invalidBtn = document.createElement("button");
      invalidBtn.type = "button";
      invalidBtn.className = "ow-btn warn";
      invalidBtn.textContent = "Load Invalid Collapsed Graph";
      invalidBtn.onclick = () => {
        stateVars.natural_person_consent = false;
        stateVars.separated_ledgers = false;
        stateVars.permissive_commons_attr = true;
        stateVars.contains_morality_score = true;
        for (const [k, cb] of checkInputs) cb.checked = stateVars[k];
        renderResult(false);
      };
      const emitBtn = document.createElement("button");
      emitBtn.type = "button";
      emitBtn.className = "ow-btn primary";
      emitBtn.textContent = "Emit Receipt to Field Journal";
      emitBtn.onclick = () => renderResult(true);
      bRow.append(validBtn, invalidBtn, emitBtn);
      form.append(bRow, outBox);
      elBody.appendChild(form);
      renderResult(false);
      return;
    }

    if (state.workbenchTab === "solar") {
      const pos = getVehiclePos();
      const params = {
        irradiance: 820,
        ratedWatts: 480,
        ambientC: pos.coolant_temp_c > 0 ? Math.min(45, Math.round(pos.coolant_temp_c)) : 24,
        loadWatts: 140,
        socPct: Math.round(pos.battery_pct),
      };
      const card = document.createElement("div");
      card.className = "ow-card";
      const out = document.createElement("div");
      out.className = "ow-notice";

      const update = () => {
        const sim = simulateSolarTwinClient(params);
        const timeStr =
          sim.hoursToBound === null
            ? "Balanced (0 W net)"
            : sim.netWatts >= 0
              ? `${sim.hoursToBound} h to 100%`
              : `${sim.hoursToBound} h to 0%`;
        out.textContent =
          `Solar Output: ${sim.solarWatts} W (cell ${sim.cellTempC} C) · Net Bus: ${sim.netWatts >= 0 ? "+" : ""}${sim.netWatts} W · ` +
          `Inverter: ${sim.inverterTempC} C (${sim.thermalDerate ? "THERMAL DERATE" : "nominal"}) · Estimate: ${timeStr}`;
      };

      const sliders = [
        ["irradiance", "Solar Irradiance (W/m2)", 0, 1200, 10],
        ["ambientC", "Ambient Temperature (C)", 0, 48, 1],
        ["loadWatts", "Camp & Workstation Load (W)", 20, 800, 10],
        ["socPct", "LiFePO4 Battery SoC (%)", 5, 100, 1],
      ];
      for (const [key, label, min, max, step] of sliders) {
        const fld = document.createElement("label");
        fld.className = "ow-field";
        const lblText = document.createElement("span");
        lblText.textContent = `${label}: ${params[key]}`;
        const inp = document.createElement("input");
        inp.type = "range";
        inp.min = String(min);
        inp.max = String(max);
        inp.step = String(step);
        inp.value = String(params[key]);
        inp.oninput = () => {
          params[key] = Number(inp.value);
          lblText.textContent = `${label}: ${params[key]}`;
          update();
        };
        fld.append(lblText, inp);
        card.appendChild(fld);
      }
      const logBtn = document.createElement("button");
      logBtn.type = "button";
      logBtn.className = "ow-btn primary";
      logBtn.textContent = "Log Solar Twin Snapshot to Field Journal";
      logBtn.onclick = () => {
        const sim = simulateSolarTwinClient(params);
        const receipt = appendReceipt({
          pack_id: state.activePackId,
          scenario_id: "workbench-solar-twin",
          choice_id: "solar-snapshot",
          verdict: sim.thermalDerate ? "held" : "accepted",
          logic_gates: ["linear-budget"],
          why: `Solar ${sim.solarWatts} W vs load ${params.loadWatts} W (net ${sim.netWatts} W, inverter ${sim.inverterTempC} C).`,
          effects: [{ scope: "project", certainty: "known", summary: out.textContent }],
        });
        dispatch("webizen:decision-receipt", receipt);
        showToast(`Solar Twin snapshot #${receipt.seq} logged`);
      };
      card.append(out, logBtn);
      elBody.appendChild(card);
      update();
      return;
    }

    if (state.workbenchTab === "holo") {
      const wt = await ensureWorldTiles();
      const pos = getVehiclePos();
      const tileSize = wt?.tile_size_m || 1000;
      const gx = Math.floor(pos.x / tileSize);
      const gz = Math.floor(pos.z / tileSize);
      const tile = wt?.tiles?.find((t) => t.grid[0] === gx && t.grid[1] === gz) || wt?.tiles?.[0];

      const card = document.createElement("div");
      card.className = "ow-card";
      const h = document.createElement("h4");
      h.textContent = tile ? `Active Tile: ${tile.tile_id} (${tile.label})` : `Computed Grid Tile [${gx}, ${gz}]`;
      const ox = tile ? tile.origin_enu_m[0] : gx * tileSize;
      const oz = tile ? tile.origin_enu_m[1] : gz * tileSize;
      const m = document.createElement("div");
      m.className = "ow-meta";
      m.textContent =
        `Global ENU: [${pos.x.toFixed(2)}, ${pos.z.toFixed(2)}] m · Floating Origin: [${ox}, ${oz}] m · ` +
        `Local Tile Offset: [${(pos.x - ox).toFixed(2)}, ${(pos.z - oz).toFixed(2)}] m · HOLO Field Kind: 0x0306`;
      const p = document.createElement("p");
      p.textContent = tile
        ? `Heightfield: ${tile.heightfield.url} (SHA-256 ${tile.heightfield.sha256.slice(0, 16)}…, elev ${tile.heightfield.min_elev_m}–${tile.heightfield.max_elev_m} m) · Scenery .10d refs: ${(tile.scenery || []).map((s) => s.id).join(", ") || "none"}`
        : "Load /data/ewm/world-tiles.json to inspect resident heightfield and .10d v2 scenery pointers.";
      card.append(h, m, p);
      elBody.appendChild(card);
    }
  }

  function renderJournal() {
    elTitle.textContent = "Local Private OPFS Field Journal";
    elSub.textContent = `Storage: ${state.storageBackend} · Places: ${state.journal.discovered_places.length} · Species: ${state.journal.scanned_species.length} · Receipts: ${state.journal.receipts.length}`;
    elBody.replaceChildren();

    const badge = document.createElement("div");
    badge.className = "ow-privacy-badge";
    badge.textContent = "100% Local Private Browser Storage (OPFS + localStorage fallback) · Zero Cloud Telemetry";
    elBody.appendChild(badge);

    const actions = document.createElement("div");
    actions.className = "ow-btn-row";
    const exportBtn = document.createElement("button");
    exportBtn.type = "button";
    exportBtn.className = "ow-btn primary";
    exportBtn.textContent = "Export Journal JSON";
    exportBtn.onclick = () => controller.exportJournal();
    actions.appendChild(exportBtn);

    if (!state.clearArmed) {
      const clearBtn = document.createElement("button");
      clearBtn.type = "button";
      clearBtn.className = "ow-btn warn";
      clearBtn.textContent = "Clear Local Journal";
      clearBtn.onclick = () => {
        state.clearArmed = true;
        renderJournal();
      };
      actions.appendChild(clearBtn);
    } else {
      const confirmBtn = document.createElement("button");
      confirmBtn.type = "button";
      confirmBtn.className = "ow-btn warn";
      confirmBtn.textContent = "Confirm Clear Local Data";
      confirmBtn.onclick = async () => {
        state.journal = makeDefaultJournal();
        state.journal.active_pack_id = state.activePackId;
        state.clearArmed = false;
        await saveJournal();
        showToast("Local Field Journal cleared.");
        renderJournal();
      };
      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "ow-btn";
      cancelBtn.textContent = "Cancel";
      cancelBtn.onclick = () => {
        state.clearArmed = false;
        renderJournal();
      };
      actions.append(confirmBtn, cancelBtn);
    }
    elBody.appendChild(actions);

    const summaryGrid = document.createElement("div");
    summaryGrid.className = "ow-grid";

    // Places
    const placesCard = document.createElement("section");
    placesCard.className = "ow-card";
    placesCard.innerHTML = `<h4>Discovered Places (${state.journal.discovered_places.length})</h4>`;
    const pList = document.createElement("p");
    pList.textContent = state.journal.discovered_places.length
      ? state.journal.discovered_places.map((p) => `${p.title} [${p.enu[0]}, ${p.enu[1]}]`).join(" · ")
      : "No places marked yet. Use Pack Switcher (P) or Binoculars (B) to log stations.";
    placesCard.appendChild(pList);

    // Species
    const spCard = document.createElement("section");
    spCard.className = "ow-card";
    spCard.innerHTML = `<h4>Scanned Species (${state.journal.scanned_species.length})</h4>`;
    const sList = document.createElement("p");
    sList.textContent = state.journal.scanned_species.length
      ? state.journal.scanned_species.map((s) => `${s.common_name} (${s.scientific_name})`).join(" · ")
      : "No species scanned yet. Press B to open Binoculars & Ecological Scanner.";
    spCard.appendChild(sList);

    // Completed scenarios
    const scCard = document.createElement("section");
    scCard.className = "ow-card";
    scCard.innerHTML = `<h4>Completed Scenarios (${state.journal.completed_scenarios.length})</h4>`;
    const cList = document.createElement("p");
    cList.textContent = state.journal.completed_scenarios.length
      ? state.journal.completed_scenarios.map((c) => `${c.title} [${c.pack_id}]`).join(" · ")
      : "No scenarios completed yet.";
    scCard.appendChild(cList);

    summaryGrid.append(placesCard, spCard, scCard);
    elBody.appendChild(summaryGrid);

    // Receipts replay ledger
    const recCard = document.createElement("section");
    recCard.className = "ow-card";
    const rh = document.createElement("h4");
    rh.textContent = `Decision & Verification Replay Receipts (${state.journal.receipts.length})`;
    recCard.appendChild(rh);

    if (state.journal.receipts.length === 0) {
      const empty = document.createElement("p");
      empty.textContent = "Receipts from Pack Scenarios (P) and QualiaDB Workbench (Q) appear here with separated Person / Community / Project / Ecology consequences.";
      recCard.appendChild(empty);
    } else {
      for (const r of [...state.journal.receipts].reverse().slice(0, 25)) {
        const item = document.createElement("div");
        item.className = "ow-card";
        const mh = document.createElement("div");
        mh.className = "ow-meta";
        mh.textContent = `#${r.seq} · ${r.pack_id}/${r.scenario_id} · ${r.verdict.toUpperCase()} · gates: [${(r.logic_gates || []).join(", ")}] · ${r.timestamp}`;
        const mw = document.createElement("p");
        mw.textContent = r.why;
        item.append(mh, mw);
        if (r.effects?.length) item.appendChild(renderEffectsTags(r.effects));
        recCard.appendChild(item);
      }
    }
    elBody.appendChild(recCard);
  }

  // Event listeners
  const onDockClick = (e) => {
    const btn = e.target.closest("[data-ow-open]");
    if (!btn) return;
    openOverlay(btn.getAttribute("data-ow-open"));
  };
  const onBackdropClick = () => closeAll();
  const onCloseClick = () => closeAll();

  const onKeyDown = (e) => {
    if (e.key === "Escape" && state.activeOverlay) {
      e.preventDefault();
      e.stopPropagation();
      closeAll();
      return;
    }

    const target = e.target;
    const isTyping =
      target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable);

    if (isTyping) {
      // Keep WASD / typing inside overlay inputs without stealing canvas controls
      if (state.activeOverlay) e.stopPropagation();
      return;
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    const key = e.key.toLowerCase();
    // Never steal W A S D when closed! Only handle P, B, Q (when qualiadb-showcase or open), J.
    if (key === "p") {
      e.preventDefault();
      openOverlay("pack");
    } else if (key === "b") {
      e.preventDefault();
      openOverlay("scanner");
    } else if (key === "j") {
      e.preventDefault();
      openOverlay("journal");
    } else if (key === "q" && (state.activePackId === "qualiadb-showcase" || state.activeOverlay === "workbench")) {
      e.preventDefault();
      openOverlay("workbench");
    }
  };

  const onPackSelectEvent = (e) => {
    const packId = e?.detail?.pack_id;
    if (typeof packId === "string" && packId && packId !== state.activePackId) {
      void selectPack(packId, { emitEvent: false });
    }
  };
  const onScannerToggleEvent = (e) => {
    const want = e?.detail?.active;
    if (want === true && state.activeOverlay !== "scanner") openOverlay("scanner");
    else if (want === false && state.activeOverlay === "scanner") closeAll();
  };
  const onJournalToggleEvent = (e) => {
    const want = e?.detail?.open;
    if (want === true && state.activeOverlay !== "journal") openOverlay("journal");
    else if (want === false && state.activeOverlay === "journal") closeAll();
  };
  const onDecisionReceiptEvent = (e) => {
    const d = e?.detail;
    if (!d || typeof d !== "object") return;
    const dup = state.journal.receipts.some(
      (r) => r.seq === d.seq && r.scenario_id === d.scenario_id && r.choice_id === d.choice_id
    );
    if (!dup) appendReceipt(d);
    if (state.activeOverlay === "journal") renderJournal();
  };
  const onSpeciesDiscoveredEvent = (e) => {
    const d = e?.detail;
    if (!d?.taxon_id) return;
    if (!state.journal.scanned_species.some((s) => s.taxon_id === d.taxon_id)) {
      state.journal.scanned_species.push({
        taxon_id: d.taxon_id,
        scientific_name: d.scientific_name || d.taxon_id,
        common_name: d.common_name || d.taxon_id,
        logged_at: nowIso(),
      });
      void saveJournal();
    }
  };
  const onActivityStateEvent = (e) => {
    const d = e?.detail;
    if (d?.toast) showToast(d.toast);
  };

  dock.addEventListener("click", onDockClick);
  backdrop.addEventListener("click", onBackdropClick);
  elClose.addEventListener("click", onCloseClick);
  document.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("webizen:pack-select", onPackSelectEvent);
  window.addEventListener("webizen:scanner-toggle", onScannerToggleEvent);
  window.addEventListener("webizen:journal-toggle", onJournalToggleEvent);
  window.addEventListener("webizen:decision-receipt", onDecisionReceiptEvent);
  window.addEventListener("webizen:species-discovered", onSpeciesDiscoveredEvent);
  window.addEventListener("webizen:activity-state", onActivityStateEvent);

  // Hydrate persisted OPFS/localStorage journal
  void (async () => {
    const { journal, backend } = await readJournalFromStorage();
    state.journal = journal;
    state.storageBackend = backend;
    state.activePackId = journal.active_pack_id || "civics-welfare";
    state.activeRoleId = journal.active_role_id || null;
    await ensurePacksDiscovered();
    await loadPackManifest(state.activePackId);
    emitJournalUpdate();
  })();

  const controller = {
    openPackSwitcher: () => openOverlay("pack"),
    openScanner: () => openOverlay("scanner"),
    openWorkbench: () => openOverlay("workbench"),
    openJournal: () => openOverlay("journal"),
    closeAll,
    selectPack: (id) => selectPack(id),
    getJournalState: () => structuredClone(state.journal),
    exportJournal: () => {
      const blob = new Blob([JSON.stringify(state.journal, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `webizen-field-journal-${new Date().toISOString().slice(0, 10)}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      showToast("Exported local Field Journal JSON.");
    },
    destroy: () => {
      clearTimeout(state.toastTimer);
      dock.removeEventListener("click", onDockClick);
      backdrop.removeEventListener("click", onBackdropClick);
      elClose.removeEventListener("click", onCloseClick);
      document.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("webizen:pack-select", onPackSelectEvent);
      window.removeEventListener("webizen:scanner-toggle", onScannerToggleEvent);
      window.removeEventListener("webizen:journal-toggle", onJournalToggleEvent);
      window.removeEventListener("webizen:decision-receipt", onDecisionReceiptEvent);
      window.removeEventListener("webizen:species-discovered", onSpeciesDiscoveredEvent);
      window.removeEventListener("webizen:activity-state", onActivityStateEvent);
      root.remove();
      if (activeController === controller) activeController = null;
    },
  };

  activeController = controller;
  window.__webizenJournalUI = controller;
  return controller;
}

// Self-initialize in browser environments without blocking SSR/Node checks
if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initOpenWorldJournalUI(), { once: true });
  } else {
    initOpenWorldJournalUI();
  }
}
