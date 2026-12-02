// Consent-Gated Live WMS / WMTS / XYZ & Geo-RDF / GeoSPARQL Layer Engine (OW-06)
// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
// Strict default-deny: ZERO external network requests on default boot until explicit visitor opt-in.

const MANIFEST_URL = "/data/ewm/geospatial-layers.json";
const WORLD_TILES_URL = "/data/ewm/world-tiles.json";
const CONSENT_STORAGE_KEY = "webizen.geo-layers.consent.v1";
const TILE_CACHE_NAME = "webizen-geo-layers-v1";
const MAX_MEMORY_TILES = 96;
const MAX_XYZ_TILES_PER_FRAME = 24;

// Default Cotter & Woodland ENU anchor matching data/ewm/world-tiles.json & tooling/build_world_tiles.py
// +X = East (m), +Z = South (m), -Z = North (m)
const DEFAULT_ANCHOR = Object.freeze({
  lat: -35.326,
  lon: 148.95,
  alt_m: 445.0,
  m_per_deg_lat: 110950.0,
  m_per_deg_lon: 90905.0,
});

const EARTH_RADIUS_M = 6378137.0;
const MAX_MERCATOR_LAT = 85.05112878;

function clamp(v, lo, hi) {
  return Math.min(hi, Math.max(lo, v));
}

export function anchorMetrics(anchor = DEFAULT_ANCHOR) {
  const lat = Number.isFinite(anchor?.lat) ? anchor.lat : DEFAULT_ANCHOR.lat;
  const lon = Number.isFinite(anchor?.lon) ? anchor.lon : DEFAULT_ANCHOR.lon;
  const alt_m = Number.isFinite(anchor?.alt_m) ? anchor.alt_m : DEFAULT_ANCHOR.alt_m;
  const isDefaultAnchor =
    Math.abs(lat - DEFAULT_ANCHOR.lat) < 1e-6 && Math.abs(lon - DEFAULT_ANCHOR.lon) < 1e-6;
  const rad = (lat * Math.PI) / 180;
  const mPerDegLat = isDefaultAnchor
    ? DEFAULT_ANCHOR.m_per_deg_lat
    : 111132.92 - 559.82 * Math.cos(2 * rad) + 1.175 * Math.cos(4 * rad);
  const mPerDegLon = isDefaultAnchor
    ? DEFAULT_ANCHOR.m_per_deg_lon
    : 111412.84 * Math.cos(rad) - 93.5 * Math.cos(3 * rad);
  return { lat, lon, alt_m, mPerDegLat, mPerDegLon };
}

export function wgs84ToEnu(lon, lat, anchor = DEFAULT_ANCHOR) {
  const m = anchorMetrics(anchor);
  return [(lon - m.lon) * m.mPerDegLon, (m.lat - lat) * m.mPerDegLat];
}

export function enuToWgs84(x, z, anchor = DEFAULT_ANCHOR) {
  const m = anchorMetrics(anchor);
  return [m.lon + x / m.mPerDegLon, m.lat - z / m.mPerDegLat];
}

export function lonLatToMercator(lon, lat) {
  const clampedLat = clamp(lat, -MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
  const x = (lon * Math.PI * EARTH_RADIUS_M) / 180;
  const sinLat = Math.sin((clampedLat * Math.PI) / 180);
  const y = (EARTH_RADIUS_M / 2) * Math.log((1 + sinLat) / (1 - sinLat));
  return [x, y];
}

export function lonLatToTile(lon, lat, zoom) {
  const n = 2 ** zoom;
  const x = clamp(Math.floor(((lon + 180) / 360) * n), 0, n - 1);
  const latRad = (clamp(lat, -MAX_MERCATOR_LAT, MAX_MERCATOR_LAT) * Math.PI) / 180;
  const y = clamp(
    Math.floor(((1 - Math.log(Math.tan(latRad) + 1 / Math.cos(latRad)) / Math.PI) / 2) * n),
    0,
    n - 1
  );
  return [x, y];
}

export function tileToBoundsWgs84(z, x, y) {
  const n = 2 ** z;
  const west = (x / n) * 360 - 180;
  const east = ((x + 1) / n) * 360 - 180;
  const north = (Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / n))) * 180) / Math.PI;
  const south = (Math.atan(Math.sinh(Math.PI * (1 - (2 * (y + 1)) / n))) * 180) / Math.PI;
  return [west, south, east, north];
}

export function parseWktToWgs84(rawWkt) {
  if (typeof rawWkt !== "string" || !rawWkt.trim()) return null;
  let text = rawWkt.trim();
  const dtIdx = text.indexOf("^^");
  if (dtIdx > 0) text = text.slice(0, dtIdx).trim();
  if ((text.startsWith('"') && text.endsWith('"')) || (text.startsWith("'") && text.endsWith("'"))) {
    text = text.slice(1, -1).trim();
  }
  const upper = text.toUpperCase();

  const pairList = (body) => {
    const out = [];
    for (const part of body.split(",")) {
      const nums = part
        .trim()
        .split(/\s+/)
        .map(Number)
        .filter(Number.isFinite);
      if (nums.length >= 2) out.push([nums[0], nums[1]]);
    }
    return out;
  };

  if (upper.startsWith("POINT")) {
    const m = /\(([^()]+)\)/.exec(text);
    if (!m) return null;
    const pts = pairList(m[1]);
    return pts[0] || null;
  }

  if (upper.startsWith("MULTIPOINT")) {
    const m = /\(\s*\(?([^)]+)\)?/.exec(text);
    if (!m) return null;
    const pts = pairList(m[1].replaceAll("(", "").replaceAll(")", ""));
    return pts[0] || null;
  }

  if (upper.startsWith("LINESTRING")) {
    const m = /\(([^()]+)\)/.exec(text);
    if (!m) return null;
    const pts = pairList(m[1]);
    if (!pts.length) return null;
    return pts[Math.floor(pts.length / 2)];
  }

  if (upper.startsWith("POLYGON")) {
    const m = /\(\(\s*([^()]+)\s*\)/.exec(text);
    if (!m) return null;
    const pts = pairList(m[1]);
    if (!pts.length) return null;
    const unique =
      pts.length > 1 && pts[0][0] === pts[pts.length - 1][0] && pts[0][1] === pts[pts.length - 1][1]
        ? pts.slice(0, -1)
        : pts;
    const sum = unique.reduce((acc, p) => [acc[0] + p[0], acc[1] + p[1]], [0, 0]);
    return [sum[0] / unique.length, sum[1] / unique.length];
  }

  return null;
}

export function buildXyzTileUrl(layer, z, x, y) {
  return String(layer.endpoint || "")
    .replaceAll("{z}", String(z))
    .replaceAll("{x}", String(x))
    .replaceAll("{y}", String(y))
    .replaceAll("{s}", "a");
}

export function buildWmsGetMapUrl(layer, boundsWgs84, widthPx = 512, heightPx = 512) {
  const [west, south, east, north] = boundsWgs84;
  const crs = layer.crs === "EPSG:4326" ? "EPSG:4326" : "EPSG:3857";
  let bbox;
  if (crs === "EPSG:4326") {
    bbox = [west, south, east, north];
  } else {
    const [minX, minY] = lonLatToMercator(west, south);
    const [maxX, maxY] = lonLatToMercator(east, north);
    bbox = [minX, minY, maxX, maxY];
  }
  const params = new URLSearchParams({
    SERVICE: "WMS",
    VERSION: "1.1.1",
    REQUEST: "GetMap",
    LAYERS: layer.wms_layers || "0",
    STYLES: "",
    FORMAT: layer.wms_format || "image/png",
    TRANSPARENT: "TRUE",
    SRS: crs,
    BBOX: bbox.map((n) => n.toFixed(6)).join(","),
    WIDTH: String(clamp(Math.round(widthPx), 64, 1024)),
    HEIGHT: String(clamp(Math.round(heightPx), 64, 1024)),
  });
  const base = String(layer.endpoint || "");
  return base + (base.includes("?") ? "&" : "?") + params.toString();
}

function unquoteTurtleLiteral(raw) {
  let s = raw.trim();
  const dt = s.indexOf('"^^');
  if (dt >= 0) s = s.slice(0, dt + 1);
  if (s.startsWith('"') && s.endsWith('"')) {
    return s
      .slice(1, -1)
      .replaceAll('\\"', '"')
      .replaceAll("\\\\", "\\");
  }
  return s;
}

function expandTurtleTerm(term, prefixes) {
  const t = term.trim();
  if (t.startsWith("<") && t.endsWith(">")) return t.slice(1, -1);
  if (t.startsWith('"')) return unquoteTurtleLiteral(t);
  const colon = t.indexOf(":");
  if (colon > 0) {
    const pre = t.slice(0, colon);
    if (prefixes.has(pre)) return prefixes.get(pre) + t.slice(colon + 1);
  }
  return t;
}

function splitTurtleStatement(line) {
  const tokens = [];
  let i = 0;
  while (i < line.length) {
    while (i < line.length && /\s/.test(line[i])) i += 1;
    if (i >= line.length) break;
    const ch = line[i];
    if (ch === '"') {
      let j = i + 1;
      while (j < line.length) {
        if (line[j] === "\\") {
          j += 2;
          continue;
        }
        if (line[j] === '"') {
          j += 1;
          break;
        }
        j += 1;
      }
      while (j < line.length && !/\s/.test(line[j]) && line[j] !== ".") j += 1;
      tokens.push(line.slice(i, j));
      i = j;
    } else if (ch === "<") {
      const end = line.indexOf(">", i + 1);
      if (end < 0) break;
      tokens.push(line.slice(i, end + 1));
      i = end + 1;
    } else {
      let j = i;
      while (j < line.length && !/\s/.test(line[j])) j += 1;
      let tok = line.slice(i, j);
      if (tok === ".") break;
      if (tok.endsWith(".") && tokens.length >= 2) tok = tok.slice(0, -1);
      if (tok) tokens.push(tok);
      i = j;
    }
  }
  return tokens;
}

export function parseTurtleGeoRdf(ttlText, fallbackAnchor = DEFAULT_ANCHOR) {
  const prefixes = new Map();
  const subjects = new Map();
  let anchor = { ...DEFAULT_ANCHOR, ...fallbackAnchor };

  for (const rawLine of String(ttlText || "").split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const prefixMatch = /^@prefix\s+([a-zA-Z0-9_-]*):\s+<([^>]+)>\s*\.?$/.exec(line);
    if (prefixMatch) {
      prefixes.set(prefixMatch[1], prefixMatch[2]);
      continue;
    }
    const parts = splitTurtleStatement(line);
    if (parts.length < 3) continue;
    const s = expandTurtleTerm(parts[0], prefixes);
    const p = expandTurtleTerm(parts[1], prefixes);
    const o = expandTurtleTerm(parts.slice(2).join(" "), prefixes);
    if (!subjects.has(s)) subjects.set(s, {});
    const bag = subjects.get(s);
    if (!bag[p]) bag[p] = [];
    bag[p].push(o);
  }

  for (const [, props] of subjects) {
    const lat = Number(props["https://webizen.au/relation/anchorLat"]?.[0]);
    const lon = Number(props["https://webizen.au/relation/anchorLon"]?.[0]);
    if (Number.isFinite(lat) && Number.isFinite(lon)) {
      anchor = { ...anchor, lat, lon };
    }
  }

  const RDF_TYPE = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
  const RDFS_LABEL = "http://www.w3.org/2000/01/rdf-schema#label";
  const AS_WKT = "http://www.opengis.net/ont/geosparql#asWKT";
  const REL = "https://webizen.au/relation/";
  const WT = "https://webizen.au/world-tiles/";

  const pins = [];
  for (const [iri, props] of subjects) {
    const types = props[RDF_TYPE] || [];
    const label = props[RDFS_LABEL]?.[0];
    if (types.includes(WT + "Spawn")) {
      const x = Number(props[REL + "posX"]?.[0]);
      const z = Number(props[REL + "posZ"]?.[0]);
      if (Number.isFinite(x) && Number.isFinite(z)) {
        const wgs84 = enuToWgs84(x, z, anchor);
        const mode = props[REL + "defaultMode"]?.[0] || "walk";
        const camp = props[REL + "isCampBay"]?.[0] === "true";
        pins.push({
          id: props[REL + "id"]?.[0] || iri.split("/").at(-1),
          title: label || iri.split("/").at(-1),
          category: camp ? "camp" : "civics",
          enu: [x, z],
          wgs84,
          iri,
          summary: `${camp ? "Camp bay" : "Waypoint"} · default ${mode}`,
        });
      }
    } else if (types.includes(WT + "TerrainTile")) {
      const wkt = props[AS_WKT]?.[0];
      const wgs84 = parseWktToWgs84(wkt);
      if (wgs84) {
        const enu = wgs84ToEnu(wgs84[0], wgs84[1], anchor);
        const minE = props[REL + "minElevM"]?.[0];
        const maxE = props[REL + "maxElevM"]?.[0];
        pins.push({
          id: props[REL + "tileId"]?.[0] || iri.split("/").at(-1),
          title: label || iri.split("/").at(-1),
          category: "civics",
          enu,
          wgs84,
          iri,
          summary:
            minE && maxE ? `Terrain tile (${minE}m – ${maxE}m)` : "Geo-RDF terrain tile",
        });
      }
    }
  }
  return pins;
}

export function parseSparqlGeoJson(data, layer, anchor = DEFAULT_ANCHOR) {
  const bindings = data?.results?.bindings;
  if (!Array.isArray(bindings)) return [];
  const pins = [];
  const seen = new Set();
  for (const row of bindings) {
    const iri = row?.item?.value || "";
    const coordRaw = row?.coord?.value || row?.wkt?.value || "";
    const wgs84 = parseWktToWgs84(coordRaw);
    if (!wgs84) continue;
    const id = (iri.split("/").at(-1) || `pin-${pins.length}`).toLowerCase();
    if (seen.has(id)) continue;
    seen.add(id);
    const enu = wgs84ToEnu(wgs84[0], wgs84[1], anchor);
    pins.push({
      id,
      title: row?.itemLabel?.value || id,
      category: layer?.pin_category || "heritage",
      enu,
      wgs84,
      iri: iri || undefined,
      summary: row?.desc?.value || undefined,
    });
  }
  return pins;
}

function parsePlaceIndexJson(data, anchor) {
  if (!Array.isArray(data?.places)) return [];
  const pins = [];
  for (const p of data.places) {
    const b = p?.bbox_wsen;
    if (!Array.isArray(b) || b.length !== 4 || !b.every(Number.isFinite)) continue;
    const lon = (b[0] + b[2]) / 2;
    const lat = (b[1] + b[3]) / 2;
    const enu = wgs84ToEnu(lon, lat, anchor);
    pins.push({
      id: String(p.id),
      title: String(p.title || p.id),
      category: "heritage",
      enu,
      wgs84: [lon, lat],
      iri: p.colocated?.[0]?.anchor_iri || p.usri,
      summary: p.journey_chapter ? `Chapter: ${p.journey_chapter}` : undefined,
    });
  }
  return pins;
}

function parseJourneysJson(data, anchor) {
  if (!Array.isArray(data?.places)) return [];
  const pins = [];
  for (const p of data.places) {
    let enu = null;
    let wgs84 = null;
    if (Array.isArray(p?.parking) && p.parking.length === 2 && p.parking.every(Number.isFinite)) {
      enu = [p.parking[0], p.parking[1]];
      wgs84 = enuToWgs84(enu[0], enu[1], anchor);
    } else if (
      Array.isArray(p?.coordinates) &&
      p.coordinates.length === 2 &&
      p.coordinates.every(Number.isFinite)
    ) {
      wgs84 = [p.coordinates[0], p.coordinates[1]];
      enu = wgs84ToEnu(wgs84[0], wgs84[1], anchor);
    }
    if (!enu) continue;
    pins.push({
      id: String(p.id),
      title: String(p.title || p.id),
      category: p.kind?.toLowerCase().includes("camp") ? "camp" : "ecology",
      enu,
      wgs84,
      iri: p.story?.asset?.iri || p.sources?.[0]?.url,
      summary: p.story?.title || p.kind,
    });
  }
  return pins;
}

function loadStoredConsent() {
  const map = new Map();
  try {
    const raw =
      typeof localStorage !== "undefined" ? localStorage.getItem(CONSENT_STORAGE_KEY) : null;
    if (!raw) return map;
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === "object") {
      for (const [layerId, entry] of Object.entries(parsed)) {
        if (entry && typeof entry.host === "string" && entry.host) {
          map.set(layerId, { host: entry.host.toLowerCase(), grantedAt: entry.grantedAt || "" });
        }
      }
    }
  } catch {
    // Ignore storage unavailability in sandboxed contexts
  }
  return map;
}

function saveStoredConsent(consentMap) {
  try {
    if (typeof localStorage === "undefined") return;
    if (!consentMap.size) {
      localStorage.removeItem(CONSENT_STORAGE_KEY);
      return;
    }
    const obj = {};
    for (const [id, entry] of consentMap) obj[id] = entry;
    localStorage.setItem(CONSENT_STORAGE_KEY, JSON.stringify(obj));
  } catch {
    // Ignore storage unavailability
  }
}

function layerHost(layer) {
  if (!layer || layer.scope !== "external") return "";
  try {
    return new URL(layer.endpoint).hostname.toLowerCase();
  } catch {
    return "";
  }
}

function isSameOriginSafePath(url) {
  return (
    typeof url === "string" &&
    url.startsWith("/") &&
    !url.startsWith("//") &&
    !url.includes("..") &&
    !url.includes("\\")
  );
}

function normalizeProjector(ctx, projector) {
  const width = Number.isFinite(projector?.width) ? projector.width : ctx.canvas?.width || 800;
  const height = Number.isFinite(projector?.height) ? projector.height : ctx.canvas?.height || 600;
  const boundsWgs84 =
    Array.isArray(projector?.boundsWgs84) && projector.boundsWgs84.length === 4
      ? projector.boundsWgs84
      : null;
  const boundsEnu =
    Array.isArray(projector?.boundsEnu) && projector.boundsEnu.length === 4
      ? projector.boundsEnu
      : null;

  const projectEnu = (x, z) => {
    if (typeof projector === "function") {
      const p = projector([x, z]);
      return projector.normalized ? [p[0] * width, p[1] * height] : p;
    }
    if (typeof projector?.enuToCanvas === "function") {
      return projector.enuToCanvas.length >= 2
        ? projector.enuToCanvas(x, z)
        : projector.enuToCanvas([x, z]);
    }
    if (boundsEnu) {
      const [minX, minZ, maxX, maxZ] = boundsEnu;
      return [((x - minX) / (maxX - minX)) * width, ((z - minZ) / (maxZ - minZ)) * height];
    }
    return [width / 2, height / 2];
  };

  return { width, height, boundsWgs84, boundsEnu, projectEnu, zoom: projector?.zoom };
}

function resolveBoundsWgs84(norm, anchor) {
  if (norm.boundsWgs84) return norm.boundsWgs84;
  if (norm.boundsEnu) {
    const [minX, minZ, maxX, maxZ] = norm.boundsEnu;
    const [west, north] = enuToWgs84(minX, minZ, anchor);
    const [east, south] = enuToWgs84(maxX, maxZ, anchor);
    return [Math.min(west, east), Math.min(south, north), Math.max(west, east), Math.max(south, north)];
  }
  return [148.927999, -35.3350131, 148.972001, -35.3169869];
}

function boundsIntersect(a, b) {
  if (!a || !b) return true;
  return a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1];
}

function injectStyles() {
  if (typeof document === "undefined" || document.getElementById("webizen-geo-layers-style")) return;
  const style = document.createElement("style");
  style.id = "webizen-geo-layers-style";
  style.textContent = `
.wgl-drawer{font:12px/1.45 system-ui,-apple-system,Segoe UI,sans-serif;color:#f2edda;background:#102d28f0;border:1px solid #d5d8b555;border-radius:10px;padding:12px;backdrop-filter:blur(12px);max-width:360px}
.wgl-header{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:8px}
.wgl-title{font-weight:700;font-size:13px;color:#fff4d4;margin:0}
.wgl-pill{font-size:10px;padding:2px 8px;border-radius:999px;background:#1a473d;border:1px solid #8cb89f55;color:#cde7d6}
.wgl-pill.active{background:#7d5b1f;border-color:#ffd484aa;color:#fff6dc}
.wgl-actions{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:8px}
.wgl-btn{font:inherit;font-size:11px;padding:5px 9px;border-radius:6px;border:1px solid #d5d8b566;background:#173e34;color:#f5eedb;cursor:pointer}
.wgl-btn:hover:not(:disabled){background:#22584a;border-color:#ffd484}
.wgl-btn:disabled{opacity:.45;cursor:not-allowed}
.wgl-btn.primary{background:#c4a15a;color:#142f28;border-color:#f0dfad;font-weight:700}
.wgl-btn.danger{background:#5d2620;border-color:#e69d8c88;color:#ffece6}
.wgl-section{margin-top:10px;border-top:1px solid #d5d8b52a;padding-top:8px}
.wgl-section-h{font-size:10px;letter-spacing:.08em;text-transform:uppercase;color:#c9d6be;margin:0 0 6px}
.wgl-card{padding:8px;border-radius:7px;background:#0b211dc8;border:1px solid #b5c4a82e;margin-bottom:6px}
.wgl-row{display:flex;align-items:center;justify-content:space-between;gap:8px}
.wgl-meta{font-size:10px;color:#bfd0bc;margin-top:3px}
.wgl-disclosure{font-size:10px;color:#e7dcb9;background:#183a31;border-left:2px solid #c4a15a;padding:4px 6px;margin:5px 0;border-radius:3px}
.wgl-controls{display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-top:6px;font-size:11px}
.wgl-banner{margin-top:8px;padding:7px 9px;border-radius:6px;background:#1b382ee6;border:1px solid #e1c57b88;color:#fff5d8;font-size:10px;line-height:1.4}
#webizen-geo-layers-fallback{position:fixed;left:16px;bottom:16px;z-index:18;display:flex;flex-direction:column;align-items:flex-start;gap:6px}
#webizen-geo-layers-fallback .wgl-drawer{max-height:58vh;overflow:auto;box-shadow:0 14px 36px #04120f88}
`;
  document.head.append(style);
}

let singleton = null;

export function createGeoLayerController(options = {}) {
  const manifestUrl = options.manifestUrl || MANIFEST_URL;
  const tilesUrl = options.tilesUrl || WORLD_TILES_URL;

  let anchor = { ...DEFAULT_ANCHOR };
  let manifest = null;
  const layers = [];
  const layerMap = new Map();
  const enabledSet = new Set();
  const drapeSet = new Set();
  const opacityMap = new Map();
  const consentLedger = loadStoredConsent(); // Map<layerId, { host, grantedAt }>
  const pinsByLayer = new Map();
  const tileMemory = new Map(); // url -> { status, bitmap, lastUsed }
  const wmsLastKeyByLayer = new Map();
  const listeners = new Set();
  let initialized = false;
  let initPromise = null;
  let drawerEl = null;
  let fallbackWrap = null;
  let fallbackOpen = false;
  let slotObserver = null;

  function emit(name, detail) {
    if (typeof window !== "undefined" && typeof window.dispatchEvent === "function") {
      window.dispatchEvent(new CustomEvent(name, { detail }));
    }
  }

  function isConsented(layerId) {
    const layer = layerMap.get(layerId);
    if (!layer) return false;
    if (layer.scope === "local" && !layer.requires_consent) return true;
    const entry = consentLedger.get(layerId);
    const expected = layerHost(layer);
    return Boolean(entry && expected && entry.host === expected);
  }

  function isActiveExternal(layer) {
    return layer.scope === "external" && isConsented(layer.id) && enabledSet.has(layer.id);
  }

  function assertExternalFetchAllowed(layer, url) {
    if (!layer || layer.scope !== "external") {
      throw new Error("External fetch refused: invalid or non-external layer");
    }
    const expectedHost = layerHost(layer);
    if (!expectedHost) {
      throw new Error(`External fetch refused: invalid endpoint host for ${layer.id}`);
    }
    if (!isConsented(layer.id)) {
      throw new Error(`Default-deny: visitor has not consented to ${layer.id} (${expectedHost})`);
    }
    if (!enabledSet.has(layer.id)) {
      throw new Error(`External fetch refused: layer ${layer.id} is not enabled`);
    }
    let parsed;
    try {
      parsed = new URL(url);
    } catch {
      throw new Error(`External fetch refused: malformed URL for ${layer.id}`);
    }
    if (parsed.protocol !== "https:" || parsed.hostname.toLowerCase() !== expectedHost) {
      throw new Error(
        `Host mismatch blocked for ${layer.id}: expected ${expectedHost}, got ${parsed.hostname}`
      );
    }
    if (parsed.pathname.includes("..") || parsed.pathname.includes("\\")) {
      throw new Error(`Unsafe path blocked for ${layer.id}`);
    }
  }

  async function authorizedExternalFetch(layer, url, fetchInit = {}) {
    assertExternalFetchAllowed(layer, url);
    return fetch(url, {
      mode: "cors",
      credentials: "omit",
      referrerPolicy: "no-referrer",
      ...fetchInit,
    });
  }

  function evictMemoryIfNeeded() {
    if (tileMemory.size <= MAX_MEMORY_TILES) return;
    const entries = [...tileMemory.entries()].sort((a, b) => a[1].lastUsed - b[1].lastUsed);
    const removeCount = tileMemory.size - MAX_MEMORY_TILES;
    for (let i = 0; i < removeCount; i += 1) {
      const [key, val] = entries[i];
      if (val.bitmap && typeof val.bitmap.close === "function") val.bitmap.close();
      tileMemory.delete(key);
    }
  }

  async function loadRasterTile(layer, url, requestRedraw) {
    if (tileMemory.has(url)) return;
    assertExternalFetchAllowed(layer, url);
    tileMemory.set(url, { status: "loading", bitmap: null, lastUsed: Date.now() });
    evictMemoryIfNeeded();

    try {
      let response = null;
      const cacheAvailable = typeof caches !== "undefined";
      const cache = cacheAvailable ? await caches.open(TILE_CACHE_NAME) : null;
      if (cache) response = await cache.match(url);

      if (!response) {
        response = await authorizedExternalFetch(layer, url);
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        if (cache) await cache.put(url, response.clone());
      }

      const blob = await response.blob();
      let bitmap;
      if (typeof createImageBitmap === "function") {
        bitmap = await createImageBitmap(blob);
      } else {
        const objUrl = URL.createObjectURL(blob);
        bitmap = await new Promise((resolve, reject) => {
          const img = new Image();
          img.onload = () => {
            URL.revokeObjectURL(objUrl);
            resolve(img);
          };
          img.onerror = () => {
            URL.revokeObjectURL(objUrl);
            reject(new Error("Image decode failed"));
          };
          img.src = objUrl;
        });
      }
      if (!isActiveExternal(layer)) {
        if (bitmap && typeof bitmap.close === "function") bitmap.close();
        tileMemory.delete(url);
        return;
      }
      tileMemory.set(url, { status: "ready", bitmap, lastUsed: Date.now() });
      emit("webizen:geo-layer-tile-ready", { layer_id: layer.id, url });
      emitLayerToggle(layer);
      if (typeof requestRedraw === "function") requestRedraw();
    } catch {
      tileMemory.set(url, { status: "error", bitmap: null, lastUsed: Date.now() });
    }
  }

  async function loadLocalGeoRdfLayer(layer) {
    if (!isSameOriginSafePath(layer.endpoint)) return [];
    const res = await fetch(layer.endpoint, { cache: "no-cache" });
    if (!res.ok) return [];
    let pins = [];
    if (layer.endpoint.endsWith(".ttl") || layer.endpoint.endsWith(".n3")) {
      const ttl = await res.text();
      pins = parseTurtleGeoRdf(ttl, anchor);
    } else {
      const json = await res.json();
      if (layer.endpoint.includes("place-index")) {
        pins = parsePlaceIndexJson(json, anchor);
      } else if (layer.endpoint.includes("journeys")) {
        pins = parseJourneysJson(json, anchor);
      }
    }
    pinsByLayer.set(layer.id, pins);
    emit("webizen:geo-pins-updated", { layer_id: layer.id, pins });
    return pins;
  }

  async function queryRemoteGeoSparql(layer, boundsOverride) {
    if (!isActiveExternal(layer)) return [];
    const b = boundsOverride || layer.bounds_wgs84 || [148.8, -35.56, 149.15, -35.22];
    const query = String(layer.sparql_query_template || "")
      .replaceAll("{{west}}", String(b[0]))
      .replaceAll("{{south}}", String(b[1]))
      .replaceAll("{{east}}", String(b[2]))
      .replaceAll("{{north}}", String(b[3]));
    const url = `${layer.endpoint}?format=json&query=${encodeURIComponent(query)}`;

    let data = null;
    const cache = typeof caches !== "undefined" ? await caches.open(TILE_CACHE_NAME) : null;
    if (cache) {
      const cached = await cache.match(url);
      if (cached) data = await cached.json();
    }
    if (!data) {
      const res = await authorizedExternalFetch(layer, url, {
        headers: { Accept: "application/sparql-results+json" },
      });
      if (!res.ok) throw new Error(`GeoSPARQL HTTP ${res.status}`);
      if (cache) await cache.put(url, res.clone());
      data = await res.json();
    }
    if (!isActiveExternal(layer)) return [];
    const pins = parseSparqlGeoJson(data, layer, anchor);
    pinsByLayer.set(layer.id, pins);
    emit("webizen:geo-pins-updated", { layer_id: layer.id, pins });
    renderDrawer();
    return pins;
  }

  function emitLayerToggle(layer) {
    emit("webizen:layer-toggle", {
      layer_id: layer.id,
      enabled: enabledSet.has(layer.id) && isConsented(layer.id),
      consented: isConsented(layer.id),
      opacity: opacityMap.get(layer.id) ?? layer.opacity ?? 0.72,
      drape_3d: drapeSet.has(layer.id),
    });
  }

  async function grantAndEnable(layerId) {
    const layer = layerMap.get(layerId);
    if (!layer || layer.scope !== "external") return false;
    const host = layerHost(layer);
    if (!host) return false;
    consentLedger.set(layerId, { host, grantedAt: new Date().toISOString() });
    saveStoredConsent(consentLedger);
    enabledSet.add(layerId);
    emitLayerToggle(layer);
    renderDrawer();
    notifySubscribers();
    if (layer.kind === "geosparql-remote") {
      try {
        await queryRemoteGeoSparql(layer);
      } catch {
        // Surface error gracefully in drawer status without crashing world
      }
    }
    return true;
  }

  async function toggleLayer(layerId, forceEnabled) {
    const layer = layerMap.get(layerId);
    if (!layer) return false;
    const next = typeof forceEnabled === "boolean" ? forceEnabled : !enabledSet.has(layerId);
    if (layer.scope === "external" && next && !isConsented(layerId)) {
      return false;
    }
    if (next) enabledSet.add(layerId);
    else enabledSet.delete(layerId);
    emitLayerToggle(layer);
    if (layer.kind === "geo-rdf-local") {
      const pins = next ? pinsByLayer.get(layerId) || [] : [];
      emit("webizen:geo-pins-updated", { layer_id: layerId, pins });
    } else if (layer.kind === "geosparql-remote") {
      if (next) {
        try {
          await queryRemoteGeoSparql(layer);
        } catch {
          // Keep layer toggleable cleanly
        }
      } else {
        emit("webizen:geo-pins-updated", { layer_id: layerId, pins: [] });
      }
    }
    renderDrawer();
    notifySubscribers();
    return true;
  }

  async function revokeLayer(layerId) {
    const layer = layerMap.get(layerId);
    const hadPins = pinsByLayer.has(layerId) || layer?.kind === "geosparql-remote";
    consentLedger.delete(layerId);
    saveStoredConsent(consentLedger);
    enabledSet.delete(layerId);
    drapeSet.delete(layerId);
    pinsByLayer.delete(layerId);
    wmsLastKeyByLayer.delete(layerId);

    if (layer) {
      const prefix = layer.endpoint.split("{")[0];
      for (const [url, entry] of [...tileMemory.entries()]) {
        if (url.startsWith(prefix)) {
          if (entry.bitmap && typeof entry.bitmap.close === "function") entry.bitmap.close();
          tileMemory.delete(url);
        }
      }
      if (hadPins) emit("webizen:geo-pins-updated", { layer_id: layerId, pins: [] });
      emitLayerToggle(layer);
    }
    renderDrawer();
    notifySubscribers();
  }

  async function revokeAll() {
    const externalIds = layers.filter((l) => l.scope === "external").map((l) => l.id);
    consentLedger.clear();
    saveStoredConsent(consentLedger);
    for (const id of externalIds) {
      const layer = layerMap.get(id);
      const hadPins = pinsByLayer.has(id) || layer?.kind === "geosparql-remote";
      enabledSet.delete(id);
      drapeSet.delete(id);
      pinsByLayer.delete(id);
      wmsLastKeyByLayer.delete(id);
      if (hadPins) emit("webizen:geo-pins-updated", { layer_id: id, pins: [] });
      if (layer) emitLayerToggle(layer);
    }
    for (const [, entry] of tileMemory) {
      if (entry.bitmap && typeof entry.bitmap.close === "function") entry.bitmap.close();
    }
    tileMemory.clear();
    if (typeof caches !== "undefined") {
      try {
        await caches.delete(TILE_CACHE_NAME);
      } catch {
        // Ignore cache deletion error
      }
    }
    renderDrawer();
    notifySubscribers();
  }

  function setDrape3d(layerId, drape) {
    const layer = layerMap.get(layerId);
    if (!layer) return;
    if (drape) drapeSet.add(layerId);
    else drapeSet.delete(layerId);
    emitLayerToggle(layer);
    renderDrawer();
  }

  function setOpacity(layerId, value) {
    const layer = layerMap.get(layerId);
    if (!layer) return;
    const clamped = clamp(Number(value), 0.05, 1.0);
    if (!Number.isFinite(clamped)) return;
    opacityMap.set(layerId, clamped);
    emitLayerToggle(layer);
    notifySubscribers();
  }

  function getActiveAttributions() {
    return layers
      .filter((l) => isActiveExternal(l))
      .map((l) => ({ id: l.id, title: l.title, attribution: l.attribution, licence: l.licence }));
  }

  function drawOnCanvas(ctx, projector) {
    if (!ctx) return;
    const norm = normalizeProjector(ctx, projector);
    const viewWgs84 = resolveBoundsWgs84(norm, anchor);
    const [west, south, east, north] = viewWgs84;
    if (east <= west || north <= south) return;
    const requestRedraw = typeof projector?.requestRedraw === "function" ? projector.requestRedraw : null;

    for (const layer of layers) {
      if (!isActiveExternal(layer)) continue;
      if (!["xyz", "wms", "wmts"].includes(layer.kind)) continue;
      if (layer.bounds_wgs84 && !boundsIntersect(viewWgs84, layer.bounds_wgs84)) continue;

      const opacity = opacityMap.get(layer.id) ?? layer.opacity ?? 0.72;
      if (layer.kind === "xyz" || layer.kind === "wmts") {
        const rawZoom = Number.isFinite(norm.zoom)
          ? norm.zoom
          : Math.round(Math.log2((360 * norm.width) / ((east - west) * 256)));
        const z = clamp(rawZoom, layer.min_zoom ?? 1, layer.max_zoom ?? 19);
        const [x0, y0] = lonLatToTile(west, north, z);
        const [x1, y1] = lonLatToTile(east, south, z);
        const minX = Math.min(x0, x1);
        const maxX = Math.max(x0, x1);
        const minY = Math.min(y0, y1);
        const maxY = Math.max(y0, y1);
        let count = 0;

        ctx.save();
        ctx.globalAlpha = opacity;
        for (let tx = minX; tx <= maxX; tx += 1) {
          for (let ty = minY; ty <= maxY; ty += 1) {
            if (count >= MAX_XYZ_TILES_PER_FRAME) break;
            count += 1;
            const url = buildXyzTileUrl(layer, z, tx, ty);
            const entry = tileMemory.get(url);
            if (!entry) {
              void loadRasterTile(layer, url, requestRedraw);
              continue;
            }
            if (entry.status === "ready" && entry.bitmap) {
              entry.lastUsed = Date.now();
              const [tw, ts, te, tn] = tileToBoundsWgs84(z, tx, ty);
              const [ew, en] = wgs84ToEnu(tw, tn, anchor);
              const [ee, es] = wgs84ToEnu(te, ts, anchor);
              const [px0, py0] = norm.projectEnu(ew, en);
              const [px1, py1] = norm.projectEnu(ee, es);
              const dx = Math.min(px0, px1);
              const dy = Math.min(py0, py1);
              const dw = Math.abs(px1 - px0);
              const dh = Math.abs(py1 - py0);
              if (dw > 0 && dh > 0) ctx.drawImage(entry.bitmap, dx, dy, dw, dh);
            }
          }
        }
        ctx.restore();
      } else if (layer.kind === "wms") {
        // Snap WMS requests to 4-decimal degree bounds and 512x512 raster so panning reuses cache cleanly
        const q = 0.002;
        const snapped = [
          Math.floor(west / q) * q,
          Math.floor(south / q) * q,
          Math.ceil(east / q) * q,
          Math.ceil(north / q) * q,
        ];
        const reqW = clamp(Math.round(norm.width), 256, 768);
        const reqH = clamp(Math.round(norm.height), 256, 768);
        const url = buildWmsGetMapUrl(layer, snapped, reqW, reqH);
        const entry = tileMemory.get(url);
        if (!entry) {
          void loadRasterTile(layer, url, requestRedraw);
        }
        const drawKey = entry?.status === "ready" ? url : wmsLastKeyByLayer.get(layer.id);
        if (entry?.status === "ready") wmsLastKeyByLayer.set(layer.id, url);
        const activeEntry = drawKey ? tileMemory.get(drawKey) : null;
        if (activeEntry?.status === "ready" && activeEntry.bitmap) {
          activeEntry.lastUsed = Date.now();
          const drawBounds = drawKey === url ? snapped : viewWgs84;
          const [ew, en] = wgs84ToEnu(drawBounds[0], drawBounds[3], anchor);
          const [ee, es] = wgs84ToEnu(drawBounds[2], drawBounds[1], anchor);
          const [px0, py0] = norm.projectEnu(ew, en);
          const [px1, py1] = norm.projectEnu(ee, es);
          ctx.save();
          ctx.globalAlpha = opacity;
          ctx.drawImage(
            activeEntry.bitmap,
            Math.min(px0, px1),
            Math.min(py0, py1),
            Math.abs(px1 - px0),
            Math.abs(py1 - py0)
          );
          ctx.restore();
        }
      }
    }
  }

  function getAllPins() {
    const out = [];
    for (const layer of layers) {
      if (!enabledSet.has(layer.id)) continue;
      if (layer.scope === "external" && !isConsented(layer.id)) continue;
      const pins = pinsByLayer.get(layer.id) || [];
      for (const p of pins) out.push({ ...p, layer_id: layer.id });
    }
    return out;
  }

  function notifySubscribers() {
    const snapshot = getState();
    for (const fn of listeners) {
      try {
        fn(snapshot);
      } catch {
        // Ignore subscriber error
      }
    }
  }

  function renderDrawer() {
    if (typeof document === "undefined" || !drawerEl) return;
    drawerEl.replaceChildren();

    const activeExt = getActiveAttributions();
    const header = document.createElement("div");
    header.className = "wgl-header";
    const hTitle = document.createElement("h3");
    hTitle.className = "wgl-title";
    hTitle.textContent = "Geospatial & Geo-RDF Layers";
    const pill = document.createElement("span");
    pill.className = `wgl-pill${activeExt.length ? " active" : ""}`;
    pill.textContent = activeExt.length
      ? `External: ${activeExt.length} active`
      : "External: Denied by default";
    header.append(hTitle, pill);
    drawerEl.append(header);

    const actions = document.createElement("div");
    actions.className = "wgl-actions";
    const revokeAllBtn = document.createElement("button");
    revokeAllBtn.type = "button";
    revokeAllBtn.className = "wgl-btn danger";
    revokeAllBtn.textContent = "Revoke All External";
    revokeAllBtn.disabled = consentLedger.size === 0 && activeExt.length === 0;
    revokeAllBtn.addEventListener("click", () => {
      void revokeAll();
    });
    actions.append(revokeAllBtn);
    drawerEl.append(actions);

    const localLayers = layers.filter((l) => l.scope === "local");
    const extLayers = layers.filter((l) => l.scope === "external");

    if (localLayers.length) {
      const sec = document.createElement("div");
      sec.className = "wgl-section";
      const sh = document.createElement("h4");
      sh.className = "wgl-section-h";
      sh.textContent = "Local Geo-RDF (Zero External Calls)";
      sec.append(sh);
      for (const layer of localLayers) {
        const card = document.createElement("div");
        card.className = "wgl-card";
        const row = document.createElement("label");
        row.className = "wgl-row";
        const left = document.createElement("span");
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = enabledSet.has(layer.id);
        cb.addEventListener("change", () => {
          void toggleLayer(layer.id, cb.checked);
        });
        left.append(cb, " ", layer.title);
        const count = document.createElement("span");
        count.className = "wgl-pill";
        count.textContent = `${(pinsByLayer.get(layer.id) || []).length} pins`;
        row.append(left, count);
        const meta = document.createElement("div");
        meta.className = "wgl-meta";
        meta.textContent = `${layer.licence} · ${layer.endpoint}`;
        card.append(row, meta);
        sec.append(card);
      }
      drawerEl.append(sec);
    }

    if (extLayers.length) {
      const sec = document.createElement("div");
      sec.className = "wgl-section";
      const sh = document.createElement("h4");
      sh.className = "wgl-section-h";
      sh.textContent = "External Layers (Opt-In Consent Required)";
      sec.append(sh);

      for (const layer of extLayers) {
        const card = document.createElement("div");
        card.className = "wgl-card";
        const consented = isConsented(layer.id);
        const enabled = enabledSet.has(layer.id) && consented;

        const row = document.createElement("div");
        row.className = "wgl-row";
        const title = document.createElement("strong");
        title.textContent = layer.title;
        const kind = document.createElement("span");
        kind.className = "wgl-pill";
        kind.textContent = layer.kind.toUpperCase();
        row.append(title, kind);
        card.append(row);

        const meta = document.createElement("div");
        meta.className = "wgl-meta";
        meta.textContent = `Host: ${layerHost(layer)} · ${layer.licence}`;
        card.append(meta);

        if (layer.host_disclosure) {
          const disc = document.createElement("div");
          disc.className = "wgl-disclosure";
          disc.textContent = layer.host_disclosure;
          card.append(disc);
        }

        const ctrl = document.createElement("div");
        ctrl.className = "wgl-controls";
        if (!consented || !enabled) {
          const consentBtn = document.createElement("button");
          consentBtn.type = "button";
          consentBtn.className = "wgl-btn primary";
          consentBtn.textContent = consented ? "Enable (Opt-in Saved)" : "Enable & Consent";
          consentBtn.addEventListener("click", () => {
            void grantAndEnable(layer.id);
          });
          ctrl.append(consentBtn);
        } else {
          const disableBtn = document.createElement("button");
          disableBtn.type = "button";
          disableBtn.className = "wgl-btn";
          disableBtn.textContent = "Hide";
          disableBtn.addEventListener("click", () => {
            void toggleLayer(layer.id, false);
          });
          ctrl.append(disableBtn);

          if (layer.kind !== "geosparql-remote") {
            const opLabel = document.createElement("label");
            opLabel.textContent = "Opacity ";
            const slider = document.createElement("input");
            slider.type = "range";
            slider.min = "0.1";
            slider.max = "1";
            slider.step = "0.05";
            slider.value = String(opacityMap.get(layer.id) ?? layer.opacity ?? 0.72);
            slider.style.width = "70px";
            slider.addEventListener("input", () => setOpacity(layer.id, slider.value));
            opLabel.append(slider);
            ctrl.append(opLabel);

            const drapeLabel = document.createElement("label");
            const drapeCb = document.createElement("input");
            drapeCb.type = "checkbox";
            drapeCb.checked = drapeSet.has(layer.id);
            drapeCb.addEventListener("change", () => setDrape3d(layer.id, drapeCb.checked));
            drapeLabel.append(drapeCb, " Drape 3D");
            ctrl.append(drapeLabel);
          } else {
            const pinBadge = document.createElement("span");
            pinBadge.className = "wgl-pill";
            pinBadge.textContent = `${(pinsByLayer.get(layer.id) || []).length} pins`;
            ctrl.append(pinBadge);
          }
        }

        if (consented) {
          const revBtn = document.createElement("button");
          revBtn.type = "button";
          revBtn.className = "wgl-btn danger";
          revBtn.textContent = "Revoke";
          revBtn.addEventListener("click", () => {
            void revokeLayer(layer.id);
          });
          ctrl.append(revBtn);
        }

        card.append(ctrl);
        sec.append(card);
      }
      drawerEl.append(sec);
    }

    if (activeExt.length) {
      const banner = document.createElement("div");
      banner.className = "wgl-banner";
      banner.setAttribute("role", "region");
      banner.setAttribute("aria-label", "Active external layer attributions");
      banner.textContent =
        "Attribution: " +
        activeExt.map((a) => `${a.title}: ${a.attribution} (${a.licence})`).join(" | ");
      drawerEl.append(banner);
    }
  }

  function mountUi(explicitContainer) {
    if (typeof document === "undefined") return;
    injectStyles();
    if (!drawerEl) {
      drawerEl = document.createElement("section");
      drawerEl.className = "wgl-drawer";
      drawerEl.id = "webizen-geo-layers-drawer";
      drawerEl.setAttribute("aria-label", "Geospatial Layers and Consent");
    }

    const slot = explicitContainer || document.getElementById("webizen-map-layers-slot");
    if (slot) {
      if (fallbackWrap && fallbackWrap.parentNode) fallbackWrap.remove();
      if (drawerEl.parentNode !== slot) {
        slot.replaceChildren(drawerEl);
        for (const layer of layers) {
          if (enabledSet.has(layer.id) && (layer.scope === "local" || isConsented(layer.id))) {
            const pins = pinsByLayer.get(layer.id);
            if (pins && pins.length) {
              emit("webizen:geo-pins-updated", { layer_id: layer.id, pins });
            }
          }
        }
      }
      renderDrawer();
      return;
    }

    if (!fallbackWrap) {
      fallbackWrap = document.createElement("div");
      fallbackWrap.id = "webizen-geo-layers-fallback";
      const toggleBtn = document.createElement("button");
      toggleBtn.type = "button";
      toggleBtn.className = "wgl-btn";
      toggleBtn.textContent = "Layers (Geo-RDF / WMS)";
      toggleBtn.setAttribute("aria-expanded", String(fallbackOpen));
      toggleBtn.addEventListener("click", () => {
        fallbackOpen = !fallbackOpen;
        toggleBtn.setAttribute("aria-expanded", String(fallbackOpen));
        drawerEl.hidden = !fallbackOpen;
      });
      drawerEl.hidden = !fallbackOpen;
      fallbackWrap.append(toggleBtn, drawerEl);
    }
    if (!fallbackWrap.parentNode && document.body) {
      document.body.append(fallbackWrap);
    }
    renderDrawer();

    if (!slotObserver && typeof MutationObserver !== "undefined" && document.documentElement) {
      slotObserver = new MutationObserver(() => {
        const discovered = document.getElementById("webizen-map-layers-slot");
        if (discovered && drawerEl.parentNode !== discovered) {
          drawerEl.hidden = false;
          mountUi(discovered);
        }
      });
      slotObserver.observe(document.documentElement, { childList: true, subtree: true });
    }
  }

  async function init(initOpts = {}) {
    if (initialized) {
      if (initOpts.container) mountUi(initOpts.container);
      return controller;
    }
    if (initPromise) return initPromise;

    initPromise = (async () => {
      if (isSameOriginSafePath(tilesUrl) && typeof fetch === "function") {
        try {
          const tilesRes = await fetch(tilesUrl, { cache: "no-cache" });
          if (tilesRes.ok) {
            const tilesJson = await tilesRes.json();
            if (tilesJson?.anchor_wgs84) {
              anchor = { ...anchor, ...tilesJson.anchor_wgs84 };
            }
          }
        } catch {
          // Keep DEFAULT_ANCHOR if world-tiles.json is unavailable
        }
      }

      if (isSameOriginSafePath(manifestUrl) && typeof fetch === "function") {
        const res = await fetch(manifestUrl, { cache: "no-cache" });
        if (res.ok) {
          manifest = await res.json();
          if (manifest?.schema === "webizen.geospatial-layer/v1" && Array.isArray(manifest.layers)) {
            layers.length = 0;
            layerMap.clear();
            for (const layer of manifest.layers) {
              layers.push(layer);
              layerMap.set(layer.id, layer);
              opacityMap.set(layer.id, layer.opacity ?? 0.72);
              // Strict default-deny: ONLY local layers may default to enabled on boot
              if (layer.scope === "local" && !layer.requires_consent && layer.default_enabled) {
                enabledSet.add(layer.id);
              }
            }
          }
        }
      }

      // Load ONLY local zero-external-call Geo-RDF layers on boot
      for (const layer of layers) {
        if (layer.scope === "local" && layer.kind === "geo-rdf-local" && enabledSet.has(layer.id)) {
          try {
            await loadLocalGeoRdfLayer(layer);
          } catch {
            // Non-fatal if a local resource is absent in partial preview
          }
        }
      }

      mountUi(initOpts.container);
      initialized = true;
      notifySubscribers();
      return controller;
    })();

    return initPromise;
  }

  function getState() {
    return {
      schema: manifest?.schema || "webizen.geospatial-layer/v1",
      default_external_consent: "deny",
      anchor_wgs84: { lat: anchor.lat, lon: anchor.lon, alt_m: anchor.alt_m },
      layers: layers.map((l) => ({
        ...l,
        consented: isConsented(l.id),
        enabled: enabledSet.has(l.id) && isConsented(l.id),
        drape_3d: drapeSet.has(l.id),
        opacity: opacityMap.get(l.id) ?? l.opacity ?? 0.72,
        pin_count: (pinsByLayer.get(l.id) || []).length,
      })),
      active_attributions: getActiveAttributions(),
    };
  }

  const controller = {
    init,
    getState,
    getLayers: () => getState().layers,
    getAllPins,
    getActiveAttributions,
    isConsented,
    grantAndEnable,
    toggleLayer,
    revokeLayer,
    revokeAll,
    setDrape3d,
    setOpacity,
    queryRemoteGeoSparql,
    drawOnCanvas,
    mountUi,
    wgs84ToEnu: (lon, lat) => wgs84ToEnu(lon, lat, anchor),
    enuToWgs84: (x, z) => enuToWgs84(x, z, anchor),
    parseWktToWgs84,
    buildXyzTileUrl,
    buildWmsGetMapUrl,
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  };

  return controller;
}

export async function initGeoLayers(options = {}) {
  if (!singleton) singleton = createGeoLayerController(options);
  if (typeof window !== "undefined") window.__webizenGeoLayers = singleton;
  return singleton.init(options);
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (!singleton) singleton = createGeoLayerController();
  window.__webizenGeoLayers = singleton;
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => {
      void initGeoLayers();
    });
  } else {
    queueMicrotask(() => {
      void initGeoLayers();
    });
  }
}
