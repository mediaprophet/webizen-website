// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Decentralised federated edge worker: HTTP 206 Partial Content Range proxy & GIS slippy-map
// tile proxy for webizen.au and assets.webizen.au under strict COEP/COOP/CORP headers.
// Zero Cloudflare R2 dependencies; all federated assets stream via env.MIRROR_ORIGINS.

const TILE_ROUTE_RE = /^\/tiles\/(osm|relief|topo|sat)\/(\d{1,2})\/(\d+)\/(\d+)\.(?:png|jpg|jpeg)$/;
const RANGE_PREFIXES = ["/intenteco/", "/poiesis/", "/humancentrichealth/", "/assets.webizen.au/"];

const UPSTREAM_USER_AGENT =
  "Webizen-Edge-Range-Proxy/0.0.41.7 (+https://webizen.au; Permissive-Commons)";

const DIGITS_ONLY_RE = /^\d+$/;
const MAX_FEDERATION_HOPS = 2;

/**
 * Validate the syntax of a single RFC 7233 `Range: bytes=...` header without needing
 * the resource total length. Rejects malformed headers (e.g. `bytes=0-10foo`,
 * `bytes=0x10-32`, `bytes=-16foo`, multi-ranges, reversed bounds) fail-closed.
 */
export function isValidRangeSyntax(rangeHeader) {
  if (!rangeHeader) return false;
  const trimmed = String(rangeHeader).trim();
  if (!trimmed.startsWith("bytes=")) return false;
  const spec = trimmed.slice(6).trim();
  if (!spec || spec.includes(",")) return false;
  const dash = spec.indexOf("-");
  if (dash < 0) return false;
  const left = spec.slice(0, dash).trim();
  const right = spec.slice(dash + 1).trim();
  if (left === "" && right === "") return false;
  if (left === "") {
    if (!DIGITS_ONLY_RE.test(right)) return false;
    const suffixLen = Number.parseInt(right, 10);
    return Number.isSafeInteger(suffixLen) && suffixLen > 0;
  }
  if (!DIGITS_ONLY_RE.test(left)) return false;
  const start = Number.parseInt(left, 10);
  if (!Number.isSafeInteger(start) || start < 0) return false;
  if (right === "") return true;
  if (!DIGITS_ONLY_RE.test(right)) return false;
  const end = Number.parseInt(right, 10);
  return Number.isSafeInteger(end) && end >= start;
}

/**
 * Parse a single RFC 7233 `Range: bytes=start-end` header against `totalSize`.
 * Returns `{ start, end, length }` or `null` when unsatisfiable / malformed.
 */
export function parseByteRange(rangeHeader, totalSize) {
  if (!isValidRangeSyntax(rangeHeader) || !Number.isInteger(totalSize) || totalSize <= 0) return null;
  const spec = String(rangeHeader).trim().slice(6).trim();
  const dash = spec.indexOf("-");
  const left = spec.slice(0, dash).trim();
  const right = spec.slice(dash + 1).trim();

  let start;
  let end;
  if (left === "") {
    const suffixLen = Number.parseInt(right, 10);
    start = Math.max(0, totalSize - suffixLen);
    end = totalSize - 1;
  } else {
    start = Number.parseInt(left, 10);
    if (start >= totalSize) return null;
    if (right === "") {
      end = totalSize - 1;
    } else {
      end = Math.min(Number.parseInt(right, 10), totalSize - 1);
    }
  }
  return { start, end, length: end - start + 1 };
}

export function isRangeAssetRoute(pathname, hostname = "") {
  const lowerHost = String(hostname || "").toLowerCase();
  const lowerPath = String(pathname || "").toLowerCase();
  if (lowerHost === "assets.webizen.au") return true;
  if (lowerPath.endsWith(".pmtiles") || lowerPath.endsWith(".hmc")) return true;
  return RANGE_PREFIXES.some((prefix) => lowerPath.startsWith(prefix));
}

export function normalizeAssetKey(pathname) {
  let decoded;
  try {
    decoded = decodeURIComponent(String(pathname || ""));
  } catch {
    return null;
  }
  // Reject traversal, backslashes, and control bytes across single and nested percent-encoding.
  let probe = decoded;
  for (let pass = 0; pass < 8; pass += 1) {
    if (probe.includes("..") || probe.includes("\\") || /[\x00-\x1f]/.test(probe)) {
      return null;
    }
    if (!probe.includes("%")) break;
    let next;
    try {
      next = decodeURIComponent(probe);
    } catch {
      return null;
    }
    if (next === probe) break;
    probe = next;
  }
  if (probe.includes("%") || probe.includes("..") || probe.includes("\\") || /[\x00-\x1f]/.test(probe)) {
    return null;
  }
  let clean = decoded.replace(/^\/+/, "");
  if (clean.toLowerCase().startsWith("assets.webizen.au/")) {
    clean = clean.slice("assets.webizen.au/".length);
  }
  if (!clean || clean.includes("..") || clean.includes("\\") || /[\x00-\x1f]/.test(clean)) {
    return null;
  }
  return clean;
}

function canonicalOriginHost(hostname) {
  const h = String(hostname || "").toLowerCase().replace(/\.+$/, "");
  return h === "www.webizen.au" ? "webizen.au" : h;
}

function isEquivalentSelfOrigin(mirrorUrl, requestUrl) {
  if (mirrorUrl.origin === requestUrl.origin) return true;
  const mirrorHost = canonicalOriginHost(mirrorUrl.hostname);
  const requestHost = canonicalOriginHost(requestUrl.hostname);
  if (mirrorHost === "assets.webizen.au" && requestHost === "assets.webizen.au") return true;
  if (mirrorHost === "webizen.au" && requestHost === "webizen.au") return true;
  return false;
}

const GITHUB_RAW_ORG_MAP = {
  intenteco: "intenteco",
  poiesis: "qualia-poiesis",
  humancentrichealth: "humancentrichealth",
};

// Local brand-clean folder slugs whose GitHub origin repository names differ.
const GITHUB_RAW_SLUG_ALIASES = {
  "poiesis/awd-estate-wagon-1996-white": "subaru-liberty-wagon-1996-white",
  "poiesis/black-mountain-comms-tower": "telstra-tower-black-mountain",
  "poiesis/compact-cabriolet-1998-red": "peugeot-306-cabriolet-red",
  "poiesis/crosscountry-estate-wagon-2006-grey": "volvo-xc70-2006-grey",
  "poiesis/orbital-roadster-exhibit": "starman-roadster-exhibit",
  "poiesis/portable-leo-field-terminal": "starlink-mini-field-terminal",
  "poiesis/touring-estate-wagon-2009-silver": "audi-a4-avant-2009-silver",
  "poiesis/touring-wagon-aero-pod-kit": "passat-mib-aero-kit",
  "poiesis/vintage-windup-camper-1980s": "jayco-vintage-windup-camper",
};

const SLUG_RE = /^[A-Za-z0-9._-]+$/;

/**
 * Resolve an upstream mirror URL for `key`. When `mirrorUrl` is the root
 * `https://raw.githubusercontent.com` origin, map `/intenteco/`, `/poiesis/`,
 * and `/humancentrichealth/` namespaces to `<org>/<repo>/main/<rest>`.
 * Generic mirror origins retain `${mirrorBase}/${key}`.
 */
export function resolveMirrorTargetUrl(mirrorBase, mirrorUrl, key) {
  if (
    mirrorUrl &&
    mirrorUrl.hostname.toLowerCase() === "raw.githubusercontent.com" &&
    (mirrorUrl.pathname === "" || mirrorUrl.pathname === "/")
  ) {
    const parts = String(key || "").split("/");
    if (parts.length < 3) return null;
    const [ns, slug, ...rest] = parts;
    const ghOrg = Object.prototype.hasOwnProperty.call(GITHUB_RAW_ORG_MAP, ns)
      ? GITHUB_RAW_ORG_MAP[ns]
      : null;
    if (!ghOrg) return null;
    if (!slug || slug === "." || slug === ".." || !SLUG_RE.test(slug)) return null;
    if (ns === "poiesis" && slug === "website") return null;
    if (rest.some((seg) => !seg || seg === "." || seg === ".." || seg.startsWith(".git"))) {
      return null;
    }
    const aliasKey = `${ns}/${slug}`;
    const ghRepo = Object.prototype.hasOwnProperty.call(GITHUB_RAW_SLUG_ALIASES, aliasKey)
      ? GITHUB_RAW_SLUG_ALIASES[aliasKey]
      : slug;
    return `${mirrorBase}/${ghOrg}/${ghRepo}/main/${rest.join("/")}`;
  }
  return `${mirrorBase}/${key}`;
}

export function inferAssetContentType(key) {
  const lower = key.toLowerCase();
  if (lower.endsWith(".vibe") || lower.endsWith(".n3") || lower.endsWith(".ttl")) {
    return "text/plain; charset=utf-8";
  }
  if (lower.endsWith(".q42.yaml") || lower.endsWith(".yaml")) {
    return "application/yaml-ld-q42; charset=utf-8";
  }
  if (lower.endsWith(".json")) return "application/json; charset=utf-8";
  if (lower.endsWith(".png")) return "image/png";
  if (lower.endsWith(".ktx2")) return "image/ktx2";
  if (lower.endsWith(".svg")) return "image/svg+xml";
  if (lower.endsWith(".wasm")) return "application/wasm";
  return "application/octet-stream";
}

export function stampRangeHeaders({
  contentType,
  contentLength,
  contentRange,
  etag,
  mirrorId,
  immutable = true,
}) {
  const headers = new Headers();
  headers.set("Content-Type", contentType || "application/octet-stream");
  headers.set("Accept-Ranges", "bytes");
  headers.set("Cross-Origin-Resource-Policy", "cross-origin");
  headers.set("Cross-Origin-Embedder-Policy", "require-corp");
  headers.set("Cross-Origin-Opener-Policy", "same-origin");
  headers.set("Access-Control-Allow-Origin", "*");
  headers.set(
    "Access-Control-Expose-Headers",
    "Content-Range, Content-Length, Accept-Ranges, ETag, X-Webizen-Mirror"
  );
  headers.set("X-Content-Type-Options", "nosniff");
  headers.set(
    "Cache-Control",
    immutable
      ? "public, max-age=31536000, immutable"
      : "public, max-age=0, must-revalidate"
  );
  if (Number.isInteger(contentLength) && contentLength >= 0) {
    headers.set("Content-Length", String(contentLength));
  }
  if (contentRange) headers.set("Content-Range", contentRange);
  if (etag) headers.set("ETag", etag);
  if (mirrorId) headers.set("X-Webizen-Mirror", mirrorId);
  return headers;
}

function buildTileUpstreamUrls(style, z, x, y) {
  switch (style) {
    case "osm":
      return [`https://tile.openstreetmap.org/${z}/${x}/${y}.png`];
    case "topo":
      return [
        `https://a.tile.opentopomap.org/${z}/${x}/${y}.png`,
        `https://server.arcgisonline.com/ArcGIS/rest/services/World_Topo_Map/MapServer/tile/${z}/${y}/${x}`,
      ];
    case "relief":
      return [
        `https://server.arcgisonline.com/ArcGIS/rest/services/World_Topo_Map/MapServer/tile/${z}/${y}/${x}`,
        `https://tile.openstreetmap.org/${z}/${x}/${y}.png`,
      ];
    case "sat":
      return [
        `https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/${z}/${y}/${x}`,
      ];
    default:
      return [];
  }
}

async function handleTileRequest(request, url, match, ctx) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Method Not Allowed", { status: 405 });
  }
  const style = match[1];
  const z = Number.parseInt(match[2], 10);
  const x = Number.parseInt(match[3], 10);
  const y = Number.parseInt(match[4], 10);
  const maxCoord = 1 << z;
  if (!Number.isInteger(z) || z < 0 || z > 19 || x < 0 || x >= maxCoord || y < 0 || y >= maxCoord) {
    return new Response("Tile coordinates out of range", { status: 400 });
  }

  const cache = typeof caches !== "undefined" && caches.default ? caches.default : null;
  const cacheKey = new Request(url.toString(), { method: "GET" });
  if (cache) {
    const cached = await cache.match(cacheKey);
    if (cached) return cached;
  }

  const candidates = buildTileUpstreamUrls(style, z, x, y);
  let lastStatus = 502;
  for (const upstreamUrl of candidates) {
    try {
      const resp = await fetch(upstreamUrl, {
        headers: {
          "User-Agent": UPSTREAM_USER_AGENT,
          Accept: "image/avif,image/webp,image/png,image/jpeg,*/*;q=0.8",
        },
        cf: { cacheEverything: true, cacheTtl: 604800 },
      });
      lastStatus = resp.status;
      if (resp.ok) {
        const headers = stampRangeHeaders({
          contentType: resp.headers.get("content-type") || (style === "sat" ? "image/jpeg" : "image/png"),
          etag: resp.headers.get("etag"),
          mirrorId: `tile-${style}`,
          immutable: false,
        });
        headers.set("Cache-Control", "public, max-age=604800, stale-while-revalidate=2592000");
        const out = new Response(request.method === "HEAD" ? null : resp.body, { status: 200, headers });
        if (cache && ctx && typeof ctx.waitUntil === "function") {
          ctx.waitUntil(cache.put(cacheKey, out.clone()));
        }
        return out;
      }
    } catch {
      lastStatus = 502;
    }
  }
  return new Response("Upstream map tile unavailable", {
    status: lastStatus,
    headers: stampRangeHeaders({
      contentType: "text/plain; charset=utf-8",
      mirrorId: "tile-unavailable",
      immutable: false,
    }),
  });
}

async function handleFederatedMirrorRange(request, url, env) {
  if (request.method === "OPTIONS") {
    const headers = stampRangeHeaders({ contentType: "text/plain; charset=utf-8", immutable: false });
    headers.set("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS");
    headers.set("Access-Control-Allow-Headers", "Range, If-None-Match");
    return new Response(null, { status: 204, headers });
  }
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Method Not Allowed", { status: 405 });
  }

  const key = normalizeAssetKey(url.pathname);
  if (!key) {
    return new Response("Invalid asset key", { status: 400 });
  }
  const rangeHeader = request.headers.get("Range");
  if (rangeHeader && !isValidRangeSyntax(rangeHeader)) {
    const headers = stampRangeHeaders({
      contentType: "text/plain; charset=utf-8",
      contentRange: "bytes */*",
      mirrorId: "range-syntax-rejected",
      immutable: false,
    });
    return new Response("Range Not Satisfiable", { status: 416, headers });
  }

  const contentType = inferAssetContentType(key);
  const immutable = /\.(?:10d|hmc|m64|qac|ktx2|f32|pmtiles)$/i.test(key);

  // Configured decentralised federated mirror origins (`env.MIRROR_ORIGINS`, comma-separated),
  // guarded against self-origin loops and excessive federation hops.
  const hopRaw = (request.headers.get("X-Webizen-Federation-Hop") || "0").trim();
  if (!DIGITS_ONLY_RE.test(hopRaw)) {
    return new Response("Malformed X-Webizen-Federation-Hop header", {
      status: 502,
      headers: stampRangeHeaders({
        contentType: "text/plain; charset=utf-8",
        mirrorId: "loop-guard-blocked",
        immutable: false,
      }),
    });
  }
  const incomingHop = Number.parseInt(hopRaw, 10);
  if (incomingHop >= MAX_FEDERATION_HOPS) {
    return new Response("Federation mirror hop limit reached", {
      status: 502,
      headers: stampRangeHeaders({
        contentType: "text/plain; charset=utf-8",
        mirrorId: "loop-guard-blocked",
        immutable: false,
      }),
    });
  }

  const rawMirrors = env && typeof env.MIRROR_ORIGINS === "string" ? env.MIRROR_ORIGINS : "";
  const mirrors = rawMirrors
    .split(",")
    .map((m) => m.trim().replace(/\/+$/, ""))
    .filter(Boolean);
  let lastStatus = 404;
  let blockedSelfLoops = 0;

  for (let i = 0; i < mirrors.length; i += 1) {
    const mirrorBase = mirrors[i];
    let mirrorUrl;
    try {
      mirrorUrl = new URL(mirrorBase);
    } catch {
      continue;
    }
    if (mirrorUrl.protocol !== "http:" && mirrorUrl.protocol !== "https:") {
      continue;
    }
    if (isEquivalentSelfOrigin(mirrorUrl, url)) {
      blockedSelfLoops += 1;
      lastStatus = 502;
      continue;
    }
    const targetUrl = resolveMirrorTargetUrl(mirrorBase, mirrorUrl, key);
    if (!targetUrl) {
      continue;
    }
    const fwdHeaders = new Headers({
      "User-Agent": UPSTREAM_USER_AGENT,
      "X-Webizen-Federation-Hop": String(incomingHop + 1),
    });
    if (rangeHeader) fwdHeaders.set("Range", rangeHeader);
    try {
      const upstream = await fetch(targetUrl, {
        method: request.method,
        headers: fwdHeaders,
        cf: { cacheEverything: true, cacheTtl: immutable ? 86400 : 300 },
      });
      lastStatus = upstream.status;
      if (upstream.status === 206) {
        const lenStr = upstream.headers.get("content-length");
        const len = lenStr ? Number.parseInt(lenStr, 10) : undefined;
        const headers = stampRangeHeaders({
          contentType: upstream.headers.get("content-type") || contentType,
          contentLength: Number.isInteger(len) ? len : undefined,
          contentRange: upstream.headers.get("content-range"),
          etag: upstream.headers.get("etag"),
          mirrorId: `mirror-failover-${i}`,
          immutable,
        });
        return new Response(request.method === "HEAD" ? null : upstream.body, {
          status: 206,
          headers,
        });
      }
      if (upstream.status === 200) {
        const lenStr = upstream.headers.get("content-length");
        const parsedLen =
          lenStr !== null && DIGITS_ONLY_RE.test(lenStr.trim())
            ? Number.parseInt(lenStr.trim(), 10)
            : undefined;
        if (rangeHeader && request.method === "HEAD") {
          if (Number.isInteger(parsedLen)) {
            const parsed = parseByteRange(rangeHeader, parsedLen);
            if (!parsed) {
              const headers = stampRangeHeaders({
                contentType: "text/plain; charset=utf-8",
                contentRange: `bytes */${parsedLen}`,
                mirrorId: `mirror-failover-${i}`,
                immutable: false,
              });
              return new Response(null, { status: 416, headers });
            }
            const headers = stampRangeHeaders({
              contentType: upstream.headers.get("content-type") || contentType,
              contentLength: parsed.length,
              contentRange: `bytes ${parsed.start}-${parsed.end}/${parsedLen}`,
              etag: upstream.headers.get("etag"),
              mirrorId: `mirror-failover-${i}`,
              immutable,
            });
            return new Response(null, { status: 206, headers });
          }
        }
        if (rangeHeader && request.method === "GET") {
          const buf = new Uint8Array(await upstream.arrayBuffer());
          const parsed = parseByteRange(rangeHeader, buf.byteLength);
          if (!parsed) {
            const headers = stampRangeHeaders({
              contentType: "text/plain; charset=utf-8",
              contentRange: `bytes */${buf.byteLength}`,
              mirrorId: `mirror-failover-${i}`,
              immutable: false,
            });
            return new Response("Range Not Satisfiable", { status: 416, headers });
          }
          const slice = buf.subarray(parsed.start, parsed.end + 1);
          const headers = stampRangeHeaders({
            contentType: upstream.headers.get("content-type") || contentType,
            contentLength: slice.byteLength,
            contentRange: `bytes ${parsed.start}-${parsed.end}/${buf.byteLength}`,
            etag: upstream.headers.get("etag"),
            mirrorId: `mirror-failover-${i}`,
            immutable,
          });
          return new Response(slice, { status: 206, headers });
        }
        const headers = stampRangeHeaders({
          contentType: upstream.headers.get("content-type") || contentType,
          contentLength: Number.isInteger(parsedLen) ? parsedLen : undefined,
          etag: upstream.headers.get("etag"),
          mirrorId: `mirror-failover-${i}`,
          immutable,
        });
        return new Response(request.method === "HEAD" ? null : upstream.body, {
          status: 200,
          headers,
        });
      }
      if (upstream.status === 416) {
        const headers = stampRangeHeaders({
          contentType: "text/plain; charset=utf-8",
          contentRange: upstream.headers.get("content-range") || "bytes */0",
          mirrorId: `mirror-failover-${i}`,
          immutable: false,
        });
        return new Response("Range Not Satisfiable", { status: 416, headers });
      }
    } catch {
      lastStatus = 502;
    }
  }

  return new Response(
    blockedSelfLoops > 0
      ? "Mirror failover refused self-origin recursion loop"
      : "Federated asset unavailable across configured mirrors",
    {
      status: blockedSelfLoops > 0 ? 502 : lastStatus,
      headers: stampRangeHeaders({
        contentType: "text/plain; charset=utf-8",
        mirrorId: blockedSelfLoops > 0 ? "self-origin-loop-blocked" : "exhausted",
        immutable: false,
      }),
    }
  );
}

function hasRawAssetTraversal(rawUrl) {
  const match = /^https?:\/\/([^/?#]+)([^?#]*)/i.exec(String(rawUrl || ""));
  if (!match) return false;
  const rawHost = match[1].split(":")[0];
  const rawPath = match[2] || "/";
  if (!isRangeAssetRoute(rawPath, rawHost)) return false;
  return normalizeAssetKey(rawPath) === null;
}

export default {
  async fetch(request, env, ctx) {
    if (hasRawAssetTraversal(request.url)) {
      return new Response("Invalid asset key", { status: 400 });
    }
    const url = new URL(request.url);
    const tileMatch = TILE_ROUTE_RE.exec(url.pathname);
    if (tileMatch) {
      return handleTileRequest(request, url, tileMatch, ctx);
    }
    if (isRangeAssetRoute(url.pathname, url.hostname)) {
      const lowerHost = String(url.hostname || "").toLowerCase();
      const lowerPath = String(url.pathname || "").toLowerCase();
      const isFederatedPrefix =
        lowerHost === "assets.webizen.au" ||
        RANGE_PREFIXES.some((prefix) => lowerPath.startsWith(prefix));
      if (!isFederatedPrefix && env && env.ASSETS && typeof env.ASSETS.fetch === "function") {
        const staticResp = await env.ASSETS.fetch(request);
        if (staticResp.status !== 404) {
          return staticResp;
        }
      }
      return handleFederatedMirrorRange(request, url, env);
    }
    if (env && env.ASSETS && typeof env.ASSETS.fetch === "function") {
      return env.ASSETS.fetch(request);
    }
    return new Response("Not Found", { status: 404 });
  },
};
