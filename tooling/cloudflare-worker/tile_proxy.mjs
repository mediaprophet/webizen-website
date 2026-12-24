// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Stateless edge CORS/CORP slippy-map tile proxy for Webizen's Australian GIS Atlas.
// Allows COEP (`Cross-Origin-Embedder-Policy: require-corp`) browsers on webizen.au
// to stream live OpenStreetMap (ODbL-1.0), Topographic DEM Relief, and Earth Imagery
// slippy tiles while 3D `.10d` / `.hmc` / `.q42` assets remain decentralised on GitHub orgs.

const TILE_ROUTE_RE = /^\/tiles\/(osm|relief|topo|sat)\/(\d{1,2})\/(\d+)\/(\d+)\.(?:png|jpg|jpeg)$/;

const UPSTREAM_USER_AGENT =
  "Webizen-Australian-GIS-Atlas/1.0 (+https://webizen.au; Permissive-Commons; ODbL-1.0)";

function buildUpstreamUrls(style, z, x, y) {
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

function stampTileHeaders(upstreamHeaders, style) {
  const headers = new Headers();
  const contentType = upstreamHeaders.get("content-type") || (style === "sat" ? "image/jpeg" : "image/png");
  headers.set("Content-Type", contentType);
  headers.set("Cross-Origin-Resource-Policy", "same-origin");
  headers.set("Access-Control-Allow-Origin", "*");
  headers.set("Cache-Control", "public, max-age=604800, stale-while-revalidate=2592000");
  headers.set("X-Content-Type-Options", "nosniff");
  const etag = upstreamHeaders.get("etag");
  if (etag) {
    headers.set("ETag", etag);
  }
  return headers;
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const match = TILE_ROUTE_RE.exec(url.pathname);
    if (!match) {
      if (env && env.ASSETS) {
        return env.ASSETS.fetch(request);
      }
      return new Response("Not Found", { status: 404 });
    }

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

    const cache = caches.default;
    const cacheKey = new Request(url.toString(), { method: "GET" });
    const cached = await cache.match(cacheKey);
    if (cached) {
      return cached;
    }

    const candidates = buildUpstreamUrls(style, z, x, y);
    let lastStatus = 502;
    for (const upstreamUrl of candidates) {
      try {
        const resp = await fetch(upstreamUrl, {
          headers: {
            "User-Agent": UPSTREAM_USER_AGENT,
            "Accept": "image/avif,image/webp,image/apng,image/png,image/jpeg,*/*;q=0.8",
          },
          cf: {
            cacheEverything: true,
            cacheTtl: 604800,
          },
        });
        lastStatus = resp.status;
        if (resp.ok) {
          const out = new Response(resp.body, {
            status: 200,
            headers: stampTileHeaders(resp.headers, style),
          });
          if (ctx && typeof ctx.waitUntil === "function") {
            ctx.waitUntil(cache.put(cacheKey, out.clone()));
          }
          return out;
        }
      } catch (_err) {
        lastStatus = 502;
      }
    }

    return new Response("Upstream map tile unavailable", {
      status: lastStatus,
      headers: {
        "Content-Type": "text/plain; charset=utf-8",
        "Cross-Origin-Resource-Policy": "same-origin",
        "Cache-Control": "no-store",
      },
    });
  },
};
