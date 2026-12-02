/*
 * Webizen Open-World — Fullscreen Interactive Map & Dijkstra Road Router (OW-05)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`OW-00`)
 */

const WORLD_TILES_URL = "/data/ewm/world-tiles.json";
const JUNCTION_SNAP_M = 16.0;

const SURFACE_COSTS = {
  bitumen: 1.0,
  gravel: 1.12,
  grass: 1.35,
  silt: 1.45,
  creek_bank: 1.55,
};

let activeMapHandle = null;

function isValidPair(pt) {
  return (
    Array.isArray(pt) &&
    pt.length >= 2 &&
    Number.isFinite(pt[0]) &&
    Number.isFinite(pt[1])
  );
}

function dist2D(a, b) {
  return Math.hypot(a[0] - b[0], a[1] - b[1]);
}

function projectPointToSegment(pt, a, b) {
  const dx = b[0] - a[0];
  const dz = b[1] - a[1];
  const lenSq = dx * dx + dz * dz;
  if (lenSq <= 1e-12) {
    return { t: 0, point: [a[0], a[1]], dist: dist2D(pt, a) };
  }
  const t = Math.max(
    0,
    Math.min(1, ((pt[0] - a[0]) * dx + (pt[1] - a[1]) * dz) / lenSq)
  );
  const px = a[0] + t * dx;
  const pz = a[1] + t * dz;
  return { t, point: [px, pz], dist: Math.hypot(pt[0] - px, pt[1] - pz) };
}

function normalizeRoadsInput(roadsOrWorld) {
  if (!roadsOrWorld) return [];
  if (Array.isArray(roadsOrWorld)) return roadsOrWorld;
  if (Array.isArray(roadsOrWorld.tiles)) {
    const out = [];
    for (const tile of roadsOrWorld.tiles) {
      for (const road of tile?.roads || []) {
        out.push(road);
      }
    }
    return out;
  }
  return [];
}

class MinHeap {
  constructor() {
    this.items = [];
  }
  push(node, cost) {
    this.items.push({ node, cost });
    this._bubbleUp(this.items.length - 1);
  }
  pop() {
    if (this.items.length === 0) return null;
    const top = this.items[0];
    const last = this.items.pop();
    if (this.items.length > 0) {
      this.items[0] = last;
      this._sinkDown(0);
    }
    return top;
  }
  get size() {
    return this.items.length;
  }
  _bubbleUp(idx) {
    while (idx > 0) {
      const parent = (idx - 1) >> 1;
      if (this.items[parent].cost <= this.items[idx].cost) break;
      const tmp = this.items[parent];
      this.items[parent] = this.items[idx];
      this.items[idx] = tmp;
      idx = parent;
    }
  }
  _sinkDown(idx) {
    const n = this.items.length;
    while (true) {
      let smallest = idx;
      const left = idx * 2 + 1;
      const right = idx * 2 + 2;
      if (left < n && this.items[left].cost < this.items[smallest].cost) {
        smallest = left;
      }
      if (right < n && this.items[right].cost < this.items[smallest].cost) {
        smallest = right;
      }
      if (smallest === idx) break;
      const tmp = this.items[smallest];
      this.items[smallest] = this.items[idx];
      this.items[idx] = tmp;
      idx = smallest;
    }
  }
}

/**
 * Pure shortest-path Dijkstra router over a collection of ENU road polylines.
 * Accepts either an array of road objects or a `world-tiles.json` index object.
 */
export function computeRoadRoute(roadsInput, startEnu, endEnu) {
  if (!isValidPair(startEnu) || !isValidPair(endEnu)) {
    throw new TypeError("computeRoadRoute requires valid [e, n] coordinate pairs.");
  }

  const rawRoads = normalizeRoadsInput(roadsInput).filter(
    (r) => Array.isArray(r?.points_enu_m) && r.points_enu_m.length >= 2
  );

  const directDist = dist2D(startEnu, endEnu);
  if (rawRoads.length === 0) {
    return {
      route_enu: [
        [startEnu[0], startEnu[1]],
        [endEnu[0], endEnu[1]],
      ],
      distance_m: directDist,
      road_names: [],
      surfaces: [],
      caravan_suitable: false,
      connected: false,
    };
  }

  // Build base vertices & segment list per road
  const nodes = []; // { x, z }
  const edges = []; // adj list of { to, cost, dist, roadIdx }
  const roadVertexIds = []; // per road: array of nodeIds matching points_enu_m
  const roadSegments = []; // { roadIdx, segIdx, aId, bId, aPt, bPt, splits: [{ t, nodeId }] }

  function addNode(x, z) {
    const id = nodes.length;
    nodes.push({ x, z });
    edges.push([]);
    return id;
  }

  function addUndirectedEdge(u, v, roadMeta, multiplier = 1.0) {
    if (u === v) return;
    const d = Math.hypot(nodes[u].x - nodes[v].x, nodes[u].z - nodes[v].z);
    const surfWeight =
      (SURFACE_COSTS[roadMeta?.surface] || 1.0) * multiplier;
    const cost = d * surfWeight;
    edges[u].push({ to: v, cost, dist: d, roadMeta });
    edges[v].push({ to: u, cost, dist: d, roadMeta });
  }

  // Deduplicate exact vertex coordinates within 0.05 m
  const exactBucket = new Map();
  function getOrCreateVertex(x, z) {
    const key = `${Math.round(x * 20)}:${Math.round(z * 20)}`;
    const list = exactBucket.get(key);
    if (list) {
      for (const id of list) {
        if (Math.hypot(nodes[id].x - x, nodes[id].z - z) <= 0.06) {
          return id;
        }
      }
    }
    const id = addNode(x, z);
    if (list) list.push(id);
    else exactBucket.set(key, [id]);
    return id;
  }

  for (let rIdx = 0; rIdx < rawRoads.length; rIdx++) {
    const road = rawRoads[rIdx];
    const pts = road.points_enu_m;
    const vIds = [];
    for (const pt of pts) {
      vIds.push(getOrCreateVertex(pt[0], pt[1]));
    }
    roadVertexIds.push(vIds);

    for (let sIdx = 0; sIdx < pts.length - 1; sIdx++) {
      roadSegments.push({
        roadIdx: rIdx,
        segIdx: sIdx,
        aId: vIds[sIdx],
        bId: vIds[sIdx + 1],
        aPt: pts[sIdx],
        bPt: pts[sIdx + 1],
        splits: [],
      });
    }
  }

  function insertSplitOnSegment(seg, t, pt) {
    if (t <= 1e-4) return seg.aId;
    if (t >= 1 - 1e-4) return seg.bId;
    for (const existing of seg.splits) {
      if (Math.abs(existing.t - t) <= 1e-4) return existing.nodeId;
    }
    const nodeId = addNode(pt[0], pt[1]);
    seg.splits.push({ t, nodeId });
    return nodeId;
  }

  // Connect road endpoints onto nearest other road segment within JUNCTION_SNAP_M
  for (let rIdx = 0; rIdx < rawRoads.length; rIdx++) {
    const vIds = roadVertexIds[rIdx];
    const endpointIndices = vIds.length > 1 ? [0, vIds.length - 1] : [0];
    for (const endIdx of endpointIndices) {
      const nodeId = vIds[endIdx];
      const pt = [nodes[nodeId].x, nodes[nodeId].z];
      let best = null;

      for (const seg of roadSegments) {
        if (seg.roadIdx === rIdx) continue;
        const proj = projectPointToSegment(pt, seg.aPt, seg.bPt);
        if (proj.dist <= JUNCTION_SNAP_M && (!best || proj.dist < best.dist)) {
          best = { seg, ...proj };
        }
      }

      if (best) {
        const targetNodeId = insertSplitOnSegment(best.seg, best.t, best.point);
        if (targetNodeId !== nodeId) {
          addUndirectedEdge(nodeId, targetNodeId, rawRoads[rIdx], 1.15);
        }
      }
    }
  }

  // Snap startEnu and endEnu onto closest road segments
  function snapPointToNetwork(pt) {
    let best = null;
    for (const seg of roadSegments) {
      const proj = projectPointToSegment(pt, seg.aPt, seg.bPt);
      if (!best || proj.dist < best.dist) {
        best = { seg, ...proj };
      }
    }
    if (!best) return null;
    return {
      nodeId: insertSplitOnSegment(best.seg, best.t, best.point),
      snappedPt: best.point,
      snapDist: best.dist,
    };
  }

  const startSnap = snapPointToNetwork(startEnu);
  const endSnap = snapPointToNetwork(endEnu);

  if (!startSnap || !endSnap) {
    return {
      route_enu: [
        [startEnu[0], startEnu[1]],
        [endEnu[0], endEnu[1]],
      ],
      distance_m: directDist,
      road_names: [],
      surfaces: [],
      caravan_suitable: false,
      connected: false,
    };
  }

  // Materialize all road segments (including split nodes) as graph edges
  for (const seg of roadSegments) {
    const meta = rawRoads[seg.roadIdx];
    if (seg.splits.length === 0) {
      addUndirectedEdge(seg.aId, seg.bId, meta);
    } else {
      seg.splits.sort((a, b) => a.t - b.t);
      let prevId = seg.aId;
      for (const sp of seg.splits) {
        addUndirectedEdge(prevId, sp.nodeId, meta);
        prevId = sp.nodeId;
      }
      addUndirectedEdge(prevId, seg.bId, meta);
    }
  }

  // Run Dijkstra from startSnap.nodeId to endSnap.nodeId
  const n = nodes.length;
  const distCost = new Float64Array(n);
  distCost.fill(Infinity);
  const prevNode = new Int32Array(n);
  prevNode.fill(-1);
  const prevEdgeMeta = new Array(n).fill(null);

  distCost[startSnap.nodeId] = 0;
  const heap = new MinHeap();
  heap.push(startSnap.nodeId, 0);

  while (heap.size > 0) {
    const top = heap.pop();
    if (!top) break;
    const u = top.node;
    if (top.cost > distCost[u]) continue;
    if (u === endSnap.nodeId) break;

    for (const edge of edges[u]) {
      const nextCost = top.cost + edge.cost;
      if (nextCost < distCost[edge.to]) {
        distCost[edge.to] = nextCost;
        prevNode[edge.to] = u;
        prevEdgeMeta[edge.to] = edge.roadMeta;
        heap.push(edge.to, nextCost);
      }
    }
  }

  if (!Number.isFinite(distCost[endSnap.nodeId])) {
    return {
      route_enu: [
        [startEnu[0], startEnu[1]],
        [endEnu[0], endEnu[1]],
      ],
      distance_m: directDist,
      road_names: [],
      surfaces: [],
      caravan_suitable: false,
      connected: false,
    };
  }

  // Reconstruct path
  const nodePath = [];
  const roadNamesSet = new Set();
  const surfacesSet = new Set();
  let caravanSuitable = true;

  let cur = endSnap.nodeId;
  while (cur !== -1) {
    nodePath.push(cur);
    const meta = prevEdgeMeta[cur];
    if (meta) {
      if (meta.name) roadNamesSet.add(meta.name);
      if (meta.surface) surfacesSet.add(meta.surface);
      if (meta.caravan_suitable === false) caravanSuitable = false;
    }
    if (cur === startSnap.nodeId) break;
    cur = prevNode[cur];
  }
  nodePath.reverse();

  const route = [];
  if (startSnap.snapDist > 1.5) {
    route.push([startEnu[0], startEnu[1]]);
  }
  for (const id of nodePath) {
    const pt = [nodes[id].x, nodes[id].z];
    const last = route[route.length - 1];
    if (!last || dist2D(last, pt) > 0.05) {
      route.push(pt);
    }
  }
  if (endSnap.snapDist > 1.5) {
    const last = route[route.length - 1];
    if (!last || dist2D(last, endEnu) > 0.05) {
      route.push([endEnu[0], endEnu[1]]);
    }
  }
  if (route.length === 1) {
    route.push([endEnu[0], endEnu[1]]);
  }

  let totalMeters = 0;
  for (let i = 1; i < route.length; i++) {
    totalMeters += dist2D(route[i - 1], route[i]);
  }

  return {
    route_enu: route,
    distance_m: Math.round(totalMeters * 10) / 10,
    road_names: [...roadNamesSet],
    surfaces: [...surfacesSet],
    caravan_suitable: caravanSuitable,
    connected: true,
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

function formatDistance(meters) {
  if (!Number.isFinite(meters) || meters < 0) return "";
  if (meters >= 1000) return `${(meters / 1000).toFixed(2)} km`;
  return `${Math.round(meters)} m`;
}

function emitBridge(name, detail) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(`webizen:${name}`, { detail }));
}

function readVehiclePosition() {
  if (typeof window === "undefined") return { x: 0, z: 0, heading_rad: 0 };
  const v = window.__webizenVehicleState;
  if (!v || typeof v !== "object") return { x: 0, z: 0, heading_rad: 0 };
  return {
    x: Number.isFinite(v.x) ? v.x : 0,
    z: Number.isFinite(v.z) ? v.z : 0,
    heading_rad: Number.isFinite(v.heading_rad)
      ? v.heading_rad
      : Number.isFinite(v.yaw_rad)
        ? v.yaw_rad
        : 0,
    driving: typeof v.driving === "boolean" ? v.driving : Boolean(v.active),
  };
}

function isEditableTarget(target) {
  if (!target) return false;
  const tag = target.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    Boolean(target.isContentEditable)
  );
}

function createMapMarkup() {
  const modal = document.createElement("section");
  modal.id = "webizen-world-map-modal";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-modal", "true");
  modal.setAttribute("aria-labelledby", "wmap-heading");
  modal.hidden = true;

  modal.innerHTML = `
    <header class="wmap-header">
      <div class="wmap-title-block">
        <h2 id="wmap-heading">Open-World Regional Map</h2>
        <span class="wmap-coords" data-role="coords">ENU 0 m E, 0 m S · Click road or POI to set GPS route</span>
      </div>
      <div class="wmap-header-actions">
        <button type="button" class="wmap-btn" data-action="zoom-in" aria-label="Zoom in">+</button>
        <button type="button" class="wmap-btn" data-action="zoom-out" aria-label="Zoom out">−</button>
        <button type="button" class="wmap-btn" data-action="center-veh">Center Rig</button>
        <button type="button" class="wmap-btn" data-action="fit-all">Fit World</button>
        <button type="button" class="wmap-btn" data-action="clear-wp" hidden>Clear Route</button>
        <button type="button" class="wmap-btn wmap-btn-amber" data-action="close" aria-label="Close map (Esc or M)">Close [Esc / M]</button>
      </div>
    </header>

    <div class="wmap-body">
      <div class="wmap-canvas-wrap">
        <canvas class="wmap-canvas" aria-label="Interactive regional map of Cotter Valley and Woodland"></canvas>

        <div class="wmap-legend" aria-hidden="true">
          <span class="wmap-legend-item"><i class="wmap-swatch" style="background:#cbd8c6"></i>Bitumen</span>
          <span class="wmap-legend-item"><i class="wmap-swatch" style="background:#cfa76b"></i>Gravel</span>
          <span class="wmap-legend-item"><i class="wmap-swatch" style="background:#76a87d"></i>Grass / Track</span>
          <span class="wmap-legend-item"><i class="wmap-swatch" style="background:#ffd484"></i>GPS Route</span>
        </div>

        <div class="wmap-inspector" data-role="inspector" hidden>
          <h3 data-role="insp-title">Selected Location</h3>
          <p data-role="insp-meta"></p>
          <div class="wmap-inspector-actions">
            <button type="button" class="wmap-btn wmap-btn-primary" data-action="insp-route">Set GPS Waypoint</button>
            <button type="button" class="wmap-btn wmap-btn-amber" data-action="insp-travel" hidden>Fast Travel</button>
          </div>
        </div>
      </div>

      <aside class="wmap-sidebar" aria-label="Places, camp bays and geospatial layers">
        <section class="wmap-panel">
          <h3>Spawns &amp; Camp Bays</h3>
          <div class="wmap-places-list" data-role="places-list"></div>
        </section>

        <section class="wmap-panel">
          <h3>WMS / WMTS &amp; Geo-RDF Layers</h3>
          <div id="webizen-map-layers-slot" data-slot="geo-layers" aria-label="Consent-gated geospatial layers">
            <p class="wmap-layers-hint" data-role="layers-hint">Local &amp; opt-in geospatial layer controls mount here.</p>
          </div>
        </section>
      </aside>
    </div>
  `;
  return modal;
}

export function initOpenWorldMap(options = {}) {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return null;
  }
  if (activeMapHandle) {
    return activeMapHandle;
  }

  const existing = document.getElementById("webizen-world-map-modal");
  const modal = existing || createMapMarkup();
  if (!existing) {
    (options.mount || document.body).appendChild(modal);
  }

  const q = (role) => modal.querySelector(`[data-role="${role}"]`);
  const canvas = modal.querySelector(".wmap-canvas");
  const coordsEl = q("coords");
  const placesListEl = q("places-list");
  const clearWpBtn = modal.querySelector('[data-action="clear-wp"]');
  const inspectorEl = q("inspector");
  const inspTitle = q("insp-title");
  const inspMeta = q("insp-meta");
  const inspRouteBtn = modal.querySelector('[data-action="insp-route"]');
  const inspTravelBtn = modal.querySelector('[data-action="insp-travel"]');

  let worldData = null;
  let allRoads = [];
  let spawns = [];
  let tiles = [];
  let isOpen = false;
  let discoveredPlaces = new Set();
  let geoPinsByLayer = new Map();

  // Camera state (center in ENU meters, scale in CSS px per meter)
  let centerEnu = [350, 40];
  let pxPerMeter = 0.28;
  let activeWaypoint = null;
  let selectedTarget = null;
  let hoverTarget = null;
  let dragging = null;
  let didDragMove = false;
  let rafId = 0;
  let destroyed = false;

  function canFastTravel(spawn) {
    if (!spawn) return false;
    return (
      spawn.id === worldData?.default_spawn ||
      Boolean(spawn.is_camp_bay) ||
      discoveredPlaces.has(spawn.id)
    );
  }

  function fitWorldBounds() {
    const rect = canvas.getBoundingClientRect();
    const viewW = rect.width || 900;
    const viewH = rect.height || 560;
    let minX = Infinity,
      maxX = -Infinity,
      minZ = Infinity,
      maxZ = -Infinity;

    for (const r of allRoads) {
      for (const p of r.points_enu_m || []) {
        if (p[0] < minX) minX = p[0];
        if (p[0] > maxX) maxX = p[0];
        if (p[1] < minZ) minZ = p[1];
        if (p[1] > maxZ) maxZ = p[1];
      }
    }
    for (const sp of spawns) {
      const p = sp.position_enu_m;
      if (isValidPair(p)) {
        if (p[0] < minX) minX = p[0];
        if (p[0] > maxX) maxX = p[0];
        if (p[1] < minZ) minZ = p[1];
        if (p[1] > maxZ) maxZ = p[1];
      }
    }
    if (!Number.isFinite(minX)) {
      centerEnu = [350, 40];
      pxPerMeter = 0.25;
      return;
    }
    centerEnu = [(minX + maxX) * 0.5, (minZ + maxZ) * 0.5];
    const spanX = Math.max(400, maxX - minX + 260);
    const spanZ = Math.max(400, maxZ - minZ + 260);
    pxPerMeter = Math.max(
      0.06,
      Math.min(4.0, Math.min(viewW / spanX, viewH / spanZ))
    );
  }

  function makeProjector(widthPx, heightPx, dpr) {
    const halfW = widthPx * 0.5;
    const halfH = heightPx * 0.5;
    const scale = pxPerMeter * dpr;

    const projectFn = (enuPt) => [
      halfW + (enuPt[0] - centerEnu[0]) * scale,
      halfH + (enuPt[1] - centerEnu[1]) * scale,
    ];
    projectFn.toCanvas = projectFn;
    projectFn.enuToCanvas = projectFn;
    projectFn.toEnu = (cx, cy) => [
      centerEnu[0] + (cx - halfW) / scale,
      centerEnu[1] + (cy - halfH) / scale,
    ];
    projectFn.canvasToEnu = projectFn.toEnu;
    projectFn.width = widthPx;
    projectFn.height = heightPx;
    projectFn.dpr = dpr;
    projectFn.scale = scale;
    projectFn.pxPerMeter = pxPerMeter;
    projectFn.centerEnu = [...centerEnu];
    projectFn.boundsEnu = [
      centerEnu[0] - halfW / scale,
      centerEnu[1] - halfH / scale,
      centerEnu[0] + halfW / scale,
      centerEnu[1] + halfH / scale,
    ];
    projectFn.anchorWgs84 = worldData?.anchor_wgs84 || null;
    return projectFn;
  }

  function renderPlacesSidebar() {
    placesListEl.replaceChildren();
    for (const sp of spawns) {
      const card = document.createElement("div");
      card.className = "wmap-place-card";
      if (selectedTarget?.id === sp.id) card.classList.add("is-selected");

      const titleBtn = document.createElement("button");
      titleBtn.type = "button";
      titleBtn.className = "wmap-place-btn";
      titleBtn.textContent = sp.label;
      titleBtn.addEventListener("click", () => {
        selectAndCenterPlace(sp);
      });

      const meta = document.createElement("div");
      meta.className = "wmap-place-meta";
      if (sp.is_camp_bay) {
        const b = document.createElement("span");
        b.className = "wmap-badge is-camp";
        b.textContent = "Camp Bay";
        meta.appendChild(b);
      }
      if (Number.isFinite(sp.max_rig_length_m)) {
        const b = document.createElement("span");
        b.className = "wmap-badge";
        b.textContent = `Rig <= ${sp.max_rig_length_m}m`;
        meta.appendChild(b);
      }
      if (discoveredPlaces.has(sp.id) || sp.id === worldData?.default_spawn) {
        const b = document.createElement("span");
        b.className = "wmap-badge";
        b.textContent = "Discovered";
        meta.appendChild(b);
      }

      const actions = document.createElement("div");
      actions.className = "wmap-place-actions";

      const routeBtn = document.createElement("button");
      routeBtn.type = "button";
      routeBtn.className = "wmap-btn wmap-btn-primary";
      routeBtn.textContent = "Route GPS";
      routeBtn.addEventListener("click", () => {
        dropWaypoint(sp.position_enu_m, sp.label, sp.id, sp);
      });

      const travelBtn = document.createElement("button");
      travelBtn.type = "button";
      travelBtn.className = "wmap-btn wmap-btn-amber";
      travelBtn.textContent = "Fast Travel";
      travelBtn.disabled = !canFastTravel(sp);
      travelBtn.addEventListener("click", () => {
        triggerFastTravel(sp);
      });

      actions.append(routeBtn, travelBtn);
      card.append(titleBtn, meta, actions);
      placesListEl.appendChild(card);
    }
  }

  function updateInspector() {
    if (!selectedTarget) {
      inspectorEl.hidden = true;
      return;
    }
    inspectorEl.hidden = false;
    inspTitle.textContent = selectedTarget.label;
    const parts = [];
    if (selectedTarget.distance_m != null) {
      parts.push(`Route ${formatDistance(selectedTarget.distance_m)}`);
    }
    if (selectedTarget.surface) {
      parts.push(selectedTarget.surface);
    }
    if (selectedTarget.spawn) {
      if (selectedTarget.spawn.is_camp_bay) parts.push("Camp Bay");
      if (Number.isFinite(selectedTarget.spawn.max_rig_length_m)) {
        parts.push(`Max rig ${selectedTarget.spawn.max_rig_length_m} m`);
      }
    }
    if (selectedTarget.summary) {
      parts.push(selectedTarget.summary);
    }
    inspMeta.textContent =
      parts.join(" · ") ||
      `ENU ${Math.round(selectedTarget.enu[0])} E, ${Math.round(selectedTarget.enu[1])} S`;

    if (selectedTarget.spawn && canFastTravel(selectedTarget.spawn)) {
      inspTravelBtn.hidden = false;
    } else {
      inspTravelBtn.hidden = true;
    }
  }

  function dropWaypoint(enu, label, id = undefined, spawn = null, metaInfo = {}) {
    const veh = readVehiclePosition();
    const routed = computeRoadRoute(allRoads, [veh.x, veh.z], enu);

    activeWaypoint = {
      id: id || `wp-${Math.round(enu[0])}-${Math.round(enu[1])}`,
      label: label || "GPS Waypoint",
      enu: [enu[0], enu[1]],
      route_enu: routed.route_enu,
      distance_m: routed.distance_m,
    };

    selectedTarget = {
      id: activeWaypoint.id,
      label: activeWaypoint.label,
      enu: activeWaypoint.enu,
      distance_m: routed.distance_m,
      surface: metaInfo.surface || routed.surfaces.join(" / "),
      summary: metaInfo.summary || "",
      spawn,
    };

    clearWpBtn.hidden = false;
    updateInspector();
    renderPlacesSidebar();

    emitBridge("waypoint-set", {
      id: activeWaypoint.id,
      label: activeWaypoint.label,
      enu: activeWaypoint.enu,
      route_enu: activeWaypoint.route_enu,
      distance_m: activeWaypoint.distance_m,
    });
    draw();
  }

  function clearWaypoint() {
    activeWaypoint = null;
    clearWpBtn.hidden = true;
    if (selectedTarget) {
      selectedTarget.distance_m = null;
      updateInspector();
    }
    emitBridge("waypoint-set", { clear: true });
    draw();
  }

  function selectAndCenterPlace(spawn) {
    centerEnu = [spawn.position_enu_m[0], spawn.position_enu_m[1]];
    pxPerMeter = Math.max(pxPerMeter, 0.55);
    const veh = readVehiclePosition();
    const routed = computeRoadRoute(allRoads, [veh.x, veh.z], spawn.position_enu_m);
    selectedTarget = {
      id: spawn.id,
      label: spawn.label,
      enu: spawn.position_enu_m,
      distance_m: routed.distance_m,
      spawn,
    };
    updateInspector();
    renderPlacesSidebar();
    draw();
  }

  function triggerFastTravel(spawn) {
    if (!canFastTravel(spawn)) return;
    emitBridge("fast-travel", { spawn_id: spawn.id, keep_rig: true });
    setOpen(false);
  }

  function findNearestTarget(enuClick) {
    const pickThresholdM = Math.max(18, 22 / pxPerMeter);

    // 1. Spawns / camp bays
    let bestSpawn = null;
    for (const sp of spawns) {
      if (!isValidPair(sp.position_enu_m)) continue;
      const d = dist2D(enuClick, sp.position_enu_m);
      if (d <= pickThresholdM && (!bestSpawn || d < bestSpawn.dist)) {
        bestSpawn = { kind: "spawn", spawn: sp, enu: sp.position_enu_m, dist: d };
      }
    }
    if (bestSpawn) return bestSpawn;

    // 2. Geo-layer pins
    let bestPin = null;
    for (const pins of geoPinsByLayer.values()) {
      for (const pin of pins) {
        if (!isValidPair(pin?.enu)) continue;
        const d = dist2D(enuClick, pin.enu);
        if (d <= pickThresholdM && (!bestPin || d < bestPin.dist)) {
          bestPin = { kind: "pin", pin, enu: pin.enu, dist: d };
        }
      }
    }
    if (bestPin) return bestPin;

    // 3. Nearest road point
    let bestRoad = null;
    for (const road of allRoads) {
      const pts = road.points_enu_m || [];
      for (let i = 0; i < pts.length - 1; i++) {
        const proj = projectPointToSegment(enuClick, pts[i], pts[i + 1]);
        if (
          proj.dist <= pickThresholdM * 2.2 &&
          (!bestRoad || proj.dist < bestRoad.dist)
        ) {
          bestRoad = {
            kind: "road",
            road,
            enu: proj.point,
            dist: proj.dist,
          };
        }
      }
    }
    if (bestRoad) return bestRoad;

    return { kind: "free", enu: enuClick, dist: 0 };
  }

  function draw() {
    if (!isOpen) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width < 10 || rect.height < 10) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.round(rect.width * dpr);
    const h = Math.round(rect.height * dpr);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const proj = makeProjector(w, h, dpr);
    const veh = readVehiclePosition();

    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = "#0b1e19";
    ctx.fillRect(0, 0, w, h);

    // 1. Optional live WMS/WMTS/raster & custom Geo-RDF hook (OW-06)
    if (
      typeof window !== "undefined" &&
      window.__webizenGeoLayers &&
      typeof window.__webizenGeoLayers.drawOnCanvas === "function"
    ) {
      try {
        ctx.save();
        window.__webizenGeoLayers.drawOnCanvas(ctx, proj);
        ctx.restore();
      } catch {
        // Never allow an external layer hook error to break map rendering
      }
    }

    // 2. Tile boundaries & labels
    const tileSize = worldData?.tile_size_m || 1000;
    ctx.save();
    ctx.strokeStyle = "rgba(156, 230, 203, 0.12)";
    ctx.lineWidth = dpr;
    ctx.font = `600 ${Math.round(10.5 * dpr)}px system-ui, sans-serif`;
    ctx.fillStyle = "rgba(194, 207, 185, 0.45)";
    for (const tile of tiles) {
      if (!isValidPair(tile.origin_enu_m)) continue;
      const [ox, oz] = tile.origin_enu_m;
      const [sx, sy] = proj([ox, oz]);
      const [ex, ey] = proj([ox + tileSize, oz + tileSize]);
      ctx.strokeRect(sx, sy, ex - sx, ey - sy);
      if (pxPerMeter >= 0.14 && tile.label) {
        ctx.fillText(tile.label, sx + 8 * dpr, sy + 16 * dpr);
      }
    }
    ctx.restore();

    // 3. Roads
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    for (const road of allRoads) {
      const pts = road.points_enu_m || [];
      if (pts.length < 2) continue;
      ctx.beginPath();
      for (let i = 0; i < pts.length; i++) {
        const [cx, cy] = proj(pts[i]);
        if (i === 0) ctx.moveTo(cx, cy);
        else ctx.lineTo(cx, cy);
      }
      const roadW = Math.max(2.5 * dpr, (road.half_width_m || 3) * 2 * proj.scale);

      ctx.setLineDash([]);
      ctx.strokeStyle = "rgba(5, 13, 11, 0.9)";
      ctx.lineWidth = roadW + 3 * dpr;
      ctx.stroke();

      if (road.caravan_suitable === false) {
        ctx.setLineDash([7 * dpr, 5 * dpr]);
      }
      if (road.surface === "bitumen") ctx.strokeStyle = "#cbd8c6";
      else if (road.surface === "gravel") ctx.strokeStyle = "#cfa76b";
      else ctx.strokeStyle = "#76a87d";
      ctx.lineWidth = roadW;
      ctx.stroke();
    }
    ctx.setLineDash([]);
    ctx.restore();

    // 4. Active GPS Route
    if (activeWaypoint?.route_enu?.length >= 2) {
      ctx.save();
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      ctx.beginPath();
      for (let i = 0; i < activeWaypoint.route_enu.length; i++) {
        const [rx, ry] = proj(activeWaypoint.route_enu[i]);
        if (i === 0) ctx.moveTo(rx, ry);
        else ctx.lineTo(rx, ry);
      }
      ctx.strokeStyle = "rgba(156, 230, 203, 0.45)";
      ctx.lineWidth = 8 * dpr;
      ctx.stroke();
      ctx.strokeStyle = "#ffd484";
      ctx.lineWidth = 3.5 * dpr;
      ctx.stroke();
      ctx.restore();
    }

    // 5. Published Geo-Layer Semantic Pins
    ctx.save();
    for (const pins of geoPinsByLayer.values()) {
      for (const pin of pins) {
        if (!isValidPair(pin?.enu)) continue;
        const [px, py] = proj(pin.enu);
        ctx.beginPath();
        ctx.arc(px, py, 5.5 * dpr, 0, Math.PI * 2);
        ctx.fillStyle = "#8ad6ea";
        ctx.fill();
        ctx.strokeStyle = "#081713";
        ctx.lineWidth = 1.6 * dpr;
        ctx.stroke();

        if (pxPerMeter >= 0.35 && pin.title) {
          ctx.font = `600 ${Math.round(11 * dpr)}px system-ui, sans-serif`;
          ctx.fillStyle = "#d9f4fc";
          ctx.fillText(pin.title, px + 8 * dpr, py + 4 * dpr);
        }
      }
    }
    ctx.restore();

    // 6. Spawns & Camp Bays
    ctx.save();
    ctx.font = `600 ${Math.round(11.5 * dpr)}px system-ui, sans-serif`;
    for (const sp of spawns) {
      if (!isValidPair(sp.position_enu_m)) continue;
      const [sx, sy] = proj(sp.position_enu_m);
      const isSel = selectedTarget?.id === sp.id;
      const r = (isSel ? 8.5 : 6.5) * dpr;

      ctx.beginPath();
      if (sp.is_camp_bay) {
        ctx.moveTo(sx, sy - r);
        ctx.lineTo(sx + r, sy + r * 0.75);
        ctx.lineTo(sx - r, sy + r * 0.75);
        ctx.closePath();
        ctx.fillStyle = isSel ? "#ffd484" : "#9ce6cb";
      } else {
        ctx.moveTo(sx, sy - r);
        ctx.lineTo(sx + r, sy);
        ctx.lineTo(sx, sy + r);
        ctx.lineTo(sx - r, sy);
        ctx.closePath();
        ctx.fillStyle = isSel ? "#ffd484" : "#efcc8e";
      }
      ctx.fill();
      ctx.strokeStyle = "#071411";
      ctx.lineWidth = 1.8 * dpr;
      ctx.stroke();

      // Label badge
      const label = sp.label;
      ctx.fillStyle = "rgba(6, 17, 14, 0.78)";
      const tw = ctx.measureText(label).width;
      ctx.fillRect(sx + 10 * dpr, sy - 9 * dpr, tw + 8 * dpr, 17 * dpr);
      ctx.fillStyle = isSel ? "#ffd484" : "#f5eedb";
      ctx.fillText(label, sx + 14 * dpr, sy + 3.5 * dpr);
    }
    ctx.restore();

    // 7. Waypoint marker
    if (activeWaypoint) {
      const [wx, wy] = proj(activeWaypoint.enu);
      ctx.save();
      ctx.beginPath();
      ctx.arc(wx, wy, 9 * dpr, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(255, 212, 132, 0.75)";
      ctx.lineWidth = 2 * dpr;
      ctx.stroke();

      ctx.beginPath();
      ctx.arc(wx, wy, 4.5 * dpr, 0, Math.PI * 2);
      ctx.fillStyle = "#ffd484";
      ctx.fill();
      ctx.restore();
    }

    // 8. Hover reticle
    if (hoverTarget) {
      const [hx, hy] = proj(hoverTarget.enu);
      ctx.save();
      ctx.beginPath();
      ctx.arc(hx, hy, 7 * dpr, 0, Math.PI * 2);
      ctx.strokeStyle = "#9ce6cb";
      ctx.lineWidth = 1.6 * dpr;
      ctx.stroke();
      ctx.restore();
    }

    // 9. Vehicle marker
    const [vx, vy] = proj([veh.x, veh.z]);
    ctx.save();
    ctx.translate(vx, vy);
    ctx.rotate(-veh.heading_rad);
    ctx.beginPath();
    ctx.moveTo(0, -10 * dpr);
    ctx.lineTo(7 * dpr, 7.5 * dpr);
    ctx.lineTo(0, 4 * dpr);
    ctx.lineTo(-7 * dpr, 7.5 * dpr);
    ctx.closePath();
    ctx.fillStyle = "#ffd484";
    ctx.fill();
    ctx.strokeStyle = "#061410";
    ctx.lineWidth = 2 * dpr;
    ctx.stroke();
    ctx.restore();

    // 10. Coords bar update
    const wpNote = activeWaypoint
      ? ` · Route to ${activeWaypoint.label} (${formatDistance(activeWaypoint.distance_m)})`
      : "";
    coordsEl.textContent = `Rig ENU ${Math.round(veh.x)} E, ${Math.round(veh.z)} S${wpNote}`;
  }

  function scheduleLoop() {
    if (!isOpen || destroyed) return;
    draw();
    rafId = window.requestAnimationFrame(scheduleLoop);
  }

  function setOpen(nextOpen, emitEvent = true) {
    const targetOpen = Boolean(nextOpen);
    if (isOpen === targetOpen) return;
    isOpen = targetOpen;
    modal.hidden = !isOpen;

    if (isOpen) {
      const veh = readVehiclePosition();
      if (!worldData) {
        centerEnu = [veh.x, veh.z];
      } else if (allRoads.length > 0 && pxPerMeter === 0.28) {
        fitWorldBounds();
      }
      renderPlacesSidebar();
      updateInspector();
      scheduleLoop();
      modal.querySelector('[data-action="close"]')?.focus({ preventScroll: true });
    } else {
      window.cancelAnimationFrame(rafId);
      const worldCanvas = document.getElementById("native-world");
      if (worldCanvas && typeof worldCanvas.focus === "function") {
        worldCanvas.focus({ preventScroll: true });
      }
    }

    if (emitEvent) {
      emitBridge("map-toggle", { open: isOpen });
    }
  }

  // Pointer pan, wheel zoom, and click-to-route
  function canvasPointToEnu(clientX, clientY) {
    const rect = canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const proj = makeProjector(
      Math.round(rect.width * dpr),
      Math.round(rect.height * dpr),
      dpr
    );
    return proj.toEnu((clientX - rect.left) * dpr, (clientY - rect.top) * dpr);
  }

  const onPointerDown = (e) => {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    canvas.setPointerCapture(e.pointerId);
    canvas.classList.add("is-panning");
    dragging = {
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      startCenter: [...centerEnu],
    };
    didDragMove = false;
  };

  const onPointerMove = (e) => {
    if (dragging && e.pointerId === dragging.pointerId) {
      const dx = e.clientX - dragging.startX;
      const dy = e.clientY - dragging.startY;
      if (Math.hypot(dx, dy) > 4) didDragMove = true;
      centerEnu = [
        dragging.startCenter[0] - dx / pxPerMeter,
        dragging.startCenter[1] - dy / pxPerMeter,
      ];
      draw();
      return;
    }
    if (isOpen) {
      const enu = canvasPointToEnu(e.clientX, e.clientY);
      hoverTarget = findNearestTarget(enu);
    }
  };

  const onPointerUp = (e) => {
    if (dragging && e.pointerId === dragging.pointerId) {
      canvas.classList.remove("is-panning");
      dragging = null;
      if (!didDragMove) {
        const enu = canvasPointToEnu(e.clientX, e.clientY);
        const hit = findNearestTarget(enu);
        if (hit.kind === "spawn") {
          dropWaypoint(hit.enu, hit.spawn.label, hit.spawn.id, hit.spawn);
        } else if (hit.kind === "pin") {
          dropWaypoint(hit.enu, hit.pin.title, hit.pin.id, null, {
            summary: hit.pin.summary || hit.pin.category,
          });
        } else if (hit.kind === "road") {
          dropWaypoint(
            hit.enu,
            hit.road.name || "Road Waypoint",
            undefined,
            null,
            { surface: hit.road.surface }
          );
        } else {
          dropWaypoint(hit.enu, "Custom Waypoint");
        }
      }
    }
  };

  const onWheel = (e) => {
    if (!isOpen) return;
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
    const nextScale = Math.max(0.05, Math.min(8.0, pxPerMeter * factor));
    const beforeEnu = canvasPointToEnu(e.clientX, e.clientY);
    pxPerMeter = nextScale;
    const afterEnu = canvasPointToEnu(e.clientX, e.clientY);
    centerEnu = [
      centerEnu[0] + (beforeEnu[0] - afterEnu[0]),
      centerEnu[1] + (beforeEnu[1] - afterEnu[1]),
    ];
    draw();
  };

  canvas.addEventListener("pointerdown", onPointerDown);
  canvas.addEventListener("pointermove", onPointerMove);
  canvas.addEventListener("pointerup", onPointerUp);
  canvas.addEventListener("pointercancel", () => {
    dragging = null;
    canvas.classList.remove("is-panning");
  });
  canvas.addEventListener("wheel", onWheel, { passive: false });

  const onModalClick = (e) => {
    const btn = e.target.closest("[data-action]");
    if (!btn) return;
    const act = btn.dataset.action;
    if (act === "close") setOpen(false);
    else if (act === "zoom-in") {
      pxPerMeter = Math.min(8.0, pxPerMeter * 1.35);
      draw();
    } else if (act === "zoom-out") {
      pxPerMeter = Math.max(0.05, pxPerMeter / 1.35);
      draw();
    } else if (act === "center-veh") {
      const v = readVehiclePosition();
      centerEnu = [v.x, v.z];
      pxPerMeter = Math.max(pxPerMeter, 0.5);
      draw();
    } else if (act === "fit-all") {
      fitWorldBounds();
      draw();
    } else if (act === "clear-wp") {
      clearWaypoint();
    } else if (act === "insp-route" && selectedTarget) {
      dropWaypoint(
        selectedTarget.enu,
        selectedTarget.label,
        selectedTarget.id,
        selectedTarget.spawn
      );
    } else if (act === "insp-travel" && selectedTarget?.spawn) {
      triggerFastTravel(selectedTarget.spawn);
    }
  };
  modal.addEventListener("click", onModalClick);

  // Global keyboard contract: NEVER steal WASD when closed; close cleanly on Esc or M
  const onKeyDown = (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (isEditableTarget(e.target)) return;

    const k = e.key;
    if (k === "m" || k === "M") {
      e.preventDefault();
      setOpen(!isOpen);
      return;
    }
    if (isOpen && k === "Escape") {
      e.preventDefault();
      setOpen(false);
    }
  };
  window.addEventListener("keydown", onKeyDown);

  const onMapToggleEvent = (e) => {
    const open = e?.detail?.open;
    if (typeof open === "boolean" && open !== isOpen) {
      setOpen(open, false);
    } else if (typeof open !== "boolean") {
      setOpen(!isOpen, false);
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
    draw();
  };

  const onLayerToggle = () => draw();

  const onJournalUpdate = (e) => {
    const places = e?.detail?.discovered_places;
    if (Array.isArray(places)) {
      discoveredPlaces = new Set(places);
      if (isOpen) {
        renderPlacesSidebar();
        updateInspector();
      }
    }
  };

  const onWaypointSetExternal = (e) => {
    const d = e?.detail;
    if (!d || d.clear) {
      activeWaypoint = null;
      clearWpBtn.hidden = true;
      draw();
      return;
    }
    if (isValidPair(d.enu)) {
      activeWaypoint = {
        id: d.id || "wp-ext",
        label: d.label || "GPS Waypoint",
        enu: d.enu,
        route_enu: Array.isArray(d.route_enu) ? d.route_enu : null,
        distance_m: Number.isFinite(d.distance_m) ? d.distance_m : null,
      };
      clearWpBtn.hidden = false;
      draw();
    }
  };

  window.addEventListener("webizen:map-toggle", onMapToggleEvent);
  window.addEventListener("webizen:geo-pins-updated", onGeoPinsUpdated);
  window.addEventListener("webizen:layer-toggle", onLayerToggle);
  window.addEventListener("webizen:journal-update", onJournalUpdate);
  window.addEventListener("webizen:waypoint-set", onWaypointSetExternal);

  loadSharedWorldTiles(options.worldTilesUrl || WORLD_TILES_URL).then((data) => {
    if (!data || destroyed) return;
    worldData = data;
    tiles = Array.isArray(data.tiles) ? data.tiles : [];
    allRoads = normalizeRoadsInput(data);
    spawns = Array.isArray(data.spawns) ? data.spawns : [];
    if (data.default_spawn) discoveredPlaces.add(data.default_spawn);
    if (isOpen) {
      fitWorldBounds();
      renderPlacesSidebar();
      draw();
    }
  });

  activeMapHandle = {
    modal,
    layersSlot: modal.querySelector("#webizen-map-layers-slot"),
    open: () => setOpen(true),
    close: () => setOpen(false),
    toggle: () => setOpen(!isOpen),
    isOpen: () => isOpen,
    computeRoadRoute: (startEnu, endEnu) =>
      computeRoadRoute(allRoads, startEnu, endEnu),
    destroy() {
      destroyed = true;
      window.cancelAnimationFrame(rafId);
      canvas.removeEventListener("pointerdown", onPointerDown);
      canvas.removeEventListener("pointermove", onPointerMove);
      canvas.removeEventListener("pointerup", onPointerUp);
      canvas.removeEventListener("wheel", onWheel);
      modal.removeEventListener("click", onModalClick);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("webizen:map-toggle", onMapToggleEvent);
      window.removeEventListener("webizen:geo-pins-updated", onGeoPinsUpdated);
      window.removeEventListener("webizen:layer-toggle", onLayerToggle);
      window.removeEventListener("webizen:journal-update", onJournalUpdate);
      window.removeEventListener("webizen:waypoint-set", onWaypointSetExternal);
      if (!existing && modal.parentNode) modal.parentNode.removeChild(modal);
      activeMapHandle = null;
    },
  };

  return activeMapHandle;
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => initOpenWorldMap(), {
      once: true,
    });
  } else {
    initOpenWorldMap();
  }
}
