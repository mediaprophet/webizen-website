# Webizen Construct Embed SDK (`dev.civics.au` Integration Guide)

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## 1. Root Construct & Canonical Place URIs

Every streaming world entry shell on `webizen.au` resolves into the shared Construct directory (`/data/ewm/construct-directory.q42`) under:

- **Root Construct:** `qualia://construct/webizen`

### Addressable Place Routes (`/p/<manifold>/<zone>/`)

| Manifold | Zone / Route | Canonical Place URI | Default Focus / Target |
| --- | --- | --- | --- |
| **M1 · Cotter Corridor** | `/p/cotter-corridor/community-grounds/` | `qualia://construct/webizen/cotter-corridor/community-grounds` | Community Grounds precinct (`nearFuture` epoch, `community-grounds.hmc`) |
| **M1 · Cotter Corridor** | `/p/cotter-corridor/skid-plant/` | `qualia://construct/webizen/cotter-corridor/skid-plant` | `skid-iso-20-plant` (ISO 20-ft containerized plant) |
| **M1 · Cotter Corridor** | `/p/cotter-corridor/living-water/` | `qualia://construct/webizen/cotter-corridor/living-water` | `reed-bed-wetland` (Living Water wetland) |
| **M1 · Cotter Corridor** | `/p/cotter-corridor/river-pontoon/` | `qualia://construct/webizen/cotter-corridor/river-pontoon` | `river-pontoon` (Cotter river landing) |
| **M2 · Field Studio** | `/p/field-studio/riparian-creek/` | `qualia://construct/webizen/field-studio/riparian-creek` | Riparian Creek & Platypus habitat (`platypus-creek`) |
| **M2 · Field Studio** | `/p/field-studio/star-taxi-pad/` | `qualia://construct/webizen/field-studio/star-taxi-pad` | `ocs-star-taxi` launch pad |
| **M0 · Heliosphere** | `/p/heliosphere/earth-orbit/` | `urn:omni:v1:physical:observable:standard:earth:wgs84` | Earth WGS84 & orbital telemetry (`earth-solar-orbit`) |
| **M0 · Heliosphere** | `/p/heliosphere/saturn/` | `urn:omni:v1:physical:observable:standard:saturn:icrf` | Saturn ICRF (`camp-to-saturn` charted trajectory) |

Root entry points:
- `/` — M1 Cotter Valley & Stromlo Corridor (`qualia://construct/webizen/cotter-corridor/community-grounds`, regional drive + streamed `.hmc` zones).
- `/native.html` — Unified EWM + Space Camp streaming runtime (`data-ewm-streaming="1"`, supports `#field-studio` and `#earth-solar-orbit`).

---

## 2. Query Parameters

Append any combination of these query parameters to `/`, `/native.html`, or any `/p/<manifold>/<zone>/` route:

| Parameter | Values | Effect |
| --- | --- | --- |
| `embed` | `1` | Enables `html.webizen-embed-mode` minimal chrome: hides top header, Proof Lab, Drive Map, Radar, and developer drawers while keeping the 3D canvas, `#webizen-explorer-bar`, `#webizen-civics-inspector`, `#native-mode-bar`, and `#star-taxi-hud` responsive down to `560px` iframe height. |
| `epoch` | `palaeo`, `pastoral`, `recent`, `present`, `nearFuture` | Selects the initial 5-epoch Time Viewport (e.g. `?epoch=nearFuture`). |
| `ewm` | `1`, `0` | Overrides the canvas `data-ewm-streaming` setting. |
| `backend` | `webgpu`, `webgl2` | Requests a specific QualiaPortal GPU backend. |

Example URL for `dev.civics.au` embedding:

```text
https://webizen.au/p/cotter-corridor/community-grounds/?epoch=nearFuture&embed=1
```

Both `tooling/world_server.py` (`:8800`) and Cloudflare Assets (`wrangler.jsonc` `"html_handling": "auto-trailing-slash"`) serve `/p/<manifold>/<zone>/index.html` cleanly with or without a trailing slash.

---

## 3. `credentialless` Iframe Embed Snippet (`dev.civics.au`)

Because `webizen.au` serves `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` for WebGPU/WASM worker support, embed using a `credentialless` iframe (or CORP-compatible framing) with an explicit `allow` policy:

```html
<iframe
  id="webizen-construct-frame"
  title="Webizen Construct — Community Grounds"
  src="https://webizen.au/p/cotter-corridor/community-grounds/?epoch=nearFuture&embed=1"
  credentialless
  loading="lazy"
  allow="fullscreen; clipboard-write"
  style="width:100%;height:640px;min-height:560px;border:1px solid #d5d8b555;border-radius:12px;background:#102d28;"
></iframe>
```

### Canvas Metadata & Zero-JSON Realm Boot Contract (`data-*`)

Each entry shell declares its Place and Realm context directly on `<canvas id="native-world">` using QualiaDB VibeScript (`.vibe`) and Q42 (`.q42`) volumes — zero JSON scene files and no user login required:
- `data-boot-vibe="/realms/cotter-community-grounds.vibe"` *(or `data-boot-vibe="inline"` with `<script id="webizen-realm-vibe" type="application/vnd.qualia.vibescript">`)*
- `data-boot-q42="/data/ewm/realms/cotter-community-grounds.q42"`
- `data-construct="qualia://construct/webizen"`
- `data-place-uri="..."` — Canonical `qualia://` or `urn:omni:v1:` Place URI
- `data-construct-graph="/data/ewm/construct-graph.q42"`
- `data-construct-dir="/data/ewm/construct-directory.q42"`
- `data-hmc-zone="/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc"` *(Cotter Community Grounds compositional `.hmc` zone)*
- `data-default-epoch="nearFuture"` *(optional initial epoch)*
- `data-focus-slug="..."` *(optional initial object/zone focus)*
- `data-default-path="camp-to-saturn"` *(optional Heliosphere charted path)*

---

## 4. `postMessage` (`webizen:place-intent`) Protocol

Parent pages on `dev.civics.au` and embedded Webizen frames communicate using structured JSON payloads typed with `type: "webizen:place-intent"`. Always validate `event.origin` on both sides before acting on a message.

### Host (`dev.civics.au`) → Iframe (`webizen.au`)

```js
const frame = document.getElementById("webizen-construct-frame");
const TARGET_ORIGIN = "https://webizen.au";

// 1. Focus a zone or asset by Place URI or slug
frame.contentWindow.postMessage(
  {
    type: "webizen:place-intent",
    action: "focus-zone",
    placeUri: "qualia://construct/webizen/cotter-corridor/skid-plant",
    focusSlug: "skid-iso-20-plant"
  },
  TARGET_ORIGIN
);

// 2. Switch 5-epoch Time Viewport ("palaeo" | "pastoral" | "recent" | "present" | "nearFuture")
frame.contentWindow.postMessage(
  {
    type: "webizen:place-intent",
    action: "set-epoch",
    epoch: "nearFuture"
  },
  TARGET_ORIGIN
);

// 3. Select a Heliosphere charted flight path
frame.contentWindow.postMessage(
  {
    type: "webizen:place-intent",
    action: "select-path",
    pathId: "camp-to-saturn"
  },
  TARGET_ORIGIN
);

// 4. Switch locomotion mode ("observe" | "walk" | "drive" | "fly")
frame.contentWindow.postMessage(
  {
    type: "webizen:place-intent",
    action: "set-mode",
    mode: "walk"
  },
  TARGET_ORIGIN
);
```

### Iframe (`webizen.au`) → Host (`dev.civics.au`)

```js
window.addEventListener("message", (event) => {
  if (event.origin !== "https://webizen.au") return;
  const msg = event.data;
  if (!msg || msg.type !== "webizen:place-intent") return;

  switch (msg.event) {
    case "ready":
      // msg.constructUri, msg.placeUri, msg.epoch, msg.embedMode
      break;
    case "place-selected":
      // msg.placeUri, msg.focusSlug, msg.label
      break;
    case "epoch-changed":
      // msg.epoch ("baseline" | "nearFuture" | "established")
      break;
    case "stem-status":
      // msg.placeUri, msg.status ("ok" | "warn"), msg.factors
      break;
  }
});
```

---

## 5. Embedded UI Elements & CSS Hooks

When `?embed=1` is active, `html.webizen-embed-mode` guarantees:
- `#webizen-explorer-bar` remains pinned at `top: 12px; left: 12px; right: 12px;` for Focus Switch (`Character` / `Car`), Character, Community Grounds, World, and Manifolds.
- `#webizen-civics-inspector` renders the active Place URI, `.wex-epoch-bar` / `.wex-epoch-pill`, `.civics-stem-ok` / `.civics-stem-warn` STEM readiness indicators, and the `.civics-uri-row` (`Copy Place URI`) control.
- `#native-mode-bar` (`Observe` / `Walk` / `Drive` / `Fly` / X-Ray lenses) remains accessible along `bottom: 12px`.
- `#star-taxi-hud` stays bounded inside `calc(100dvh - 124px)` for Orbital / Heliosphere embeds down to `560px` height.
