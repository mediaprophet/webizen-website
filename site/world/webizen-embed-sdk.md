# Webizen Spatial Field Embed SDK (`dev.civics.au` Integration Guide)

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## 1. Root Spatial Atlas & Canonical Place URIs

Every streaming spatial study shell on `webizen.au` resolves into the shared spatial directory (`/data/ewm/spatial-directory.q42`) under:

- **Root Spatial Atlas:** `qualia://spatial/webizen`

### Addressable Place Routes (`/cotter/`, `/?realm=...`, & Canonical `/p/` Entry Points)

| Region | Live Route | Canonical Place URI | Default Focus / Target |
| --- | --- | --- | --- |
| **M1 · Cotter Corridor** | `/cotter/?zone=community-grounds&epoch=nearFuture` *(or `/p/cotter-corridor/community-grounds/`)* | `qualia://spatial/webizen/cotter-corridor/community-grounds` | Community Grounds precinct (`nearFuture` epoch, `community-grounds.hmc`) |
| **M1 · Cotter Corridor** | `/cotter/?zone=skid-plant&epoch=nearFuture` | `qualia://spatial/webizen/cotter-corridor/skid-plant` | `skid-iso-20-plant` (ISO 20-ft containerized plant) |
| **M1 · Cotter Corridor** | `/cotter/?zone=living-water&epoch=nearFuture` | `qualia://spatial/webizen/cotter-corridor/living-water` | `reed-bed-wetland` (Reed-bed wetland loop) |
| **M1 · Cotter Corridor** | `/cotter/?zone=river-pontoon&epoch=present` | `qualia://spatial/webizen/cotter-corridor/river-pontoon` | `river-pontoon` (Cotter river landing) |
| **M2 · Field Studio** | `/?realm=field-studio-camp&zone=riparian-creek` *(or `/p/field-studio/riparian-creek/`)* | `qualia://spatial/webizen/field-studio/riparian-creek` | Riparian Creek & Platypus habitat (`platypus-creek`) |
| **M2 · Field Studio** | `/?realm=field-studio-camp&zone=star-taxi-pad` | `qualia://spatial/webizen/field-studio/star-taxi-pad` | `ocs-star-taxi` launch pad |
| **M0 · Heliosphere** | `/?realm=heliosphere-tour&zone=earth-orbit` *(or `/p/heliosphere/earth-orbit/`)* | `urn:omni:v1:physical:observable:standard:earth:wgs84` | Earth WGS84 & orbital telemetry (`earth-solar-orbit`) |
| **M0 · Heliosphere** | `/?realm=heliosphere-tour&zone=saturn` | `urn:omni:v1:physical:observable:standard:saturn:icrf` | Saturn ICRF (`camp-to-saturn` charted trajectory) |

Root entry points:
- `/` — Unified Earth-Anchored Public Spatial Field Atlas (`qualia://spatial/webizen`, regional catchment + streamed `.hmc` zones, `#field-studio`, `#community-grounds`, `#earth-solar-orbit`).
- `/cotter/` — Cotter Corridor & Community Grounds 5-Epoch Civics Study.
- `/lab/` — Native Proof & Verification Laboratory.

---

## 2. Query Parameters

Append any combination of these query parameters to `/`, `/cotter/`, `/lab/`, or a canonical `/p/<region>/<zone>/` route:

| Parameter | Values | Effect |
| --- | --- | --- |
| `embed` | `1` | Enables `html.webizen-embed-mode` minimal chrome: hides top header, Proof Lab, Drive Map, Radar, and developer drawers while keeping the 3D canvas, `#webizen-explorer-bar`, `#webizen-civics-inspector`, `#native-mode-bar`, and `#star-taxi-hud` responsive down to `560px` iframe height. |
| `epoch` | `palaeo`, `pastoral`, `recent`, `present`, `nearFuture` | Selects the initial 5-epoch Time Viewport (e.g. `?epoch=nearFuture`). |
| `zone` | `community-grounds`, `skid-plant`, `living-water`, `river-pontoon`, `riparian-creek`, `star-taxi-pad`, `earth-orbit`, `saturn` | Selects the focused zone inside the active realm. |
| `realm` | `public-field-atlas`, `field-studio-camp`, `cotter-community-grounds`, `heliosphere-tour` | Selects the Earth-anchored `.vibe` / `.q42` realm module. |
| `ewm` | `1`, `0` | Overrides the canvas `data-ewm-streaming` setting. |
| `backend` | `webgpu`, `webgl2` | Requests a specific QualiaPortal GPU backend. |

Example URL for `dev.civics.au` embedding:

```text
https://webizen.au/cotter/?zone=community-grounds&epoch=nearFuture&embed=1
```

Both `tooling/world_server.py` (`:8800`) and Cloudflare Workers (`worker/wrangler.jsonc` `"html_handling": "auto-trailing-slash"`) serve `/`, `/cotter/`, `/lab/`, and the canonical `/p/<region>/<zone>/` routes cleanly.

---

## 3. `credentialless` Iframe Embed Snippet (`dev.civics.au`)

Because `webizen.au` serves `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` for WebGPU/WASM worker support, embed using a `credentialless` iframe (or CORP-compatible framing) with an explicit `allow` policy:

```html
<iframe
  id="webizen-spatial-frame"
  title="Webizen Spatial Study — Community Grounds"
  src="https://webizen.au/cotter/?zone=community-grounds&amp;epoch=nearFuture&amp;embed=1"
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
- `data-spatial-root="qualia://spatial/webizen"`
- `data-place-uri="..."` — Canonical `qualia://` or `urn:omni:v1:` Place URI
- `data-spatial-graph="/data/ewm/spatial-graph.q42"`
- `data-spatial-dir="/data/ewm/spatial-directory.q42"`
- `data-hmc-zone="/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc"` *(Cotter Community Grounds compositional `.hmc` zone)*
- `data-default-epoch="nearFuture"` *(optional initial epoch)*
- `data-focus-slug="..."` *(optional initial object/zone focus)*
- `data-default-path="camp-to-saturn"` *(optional Heliosphere charted path)*

---

## 4. `postMessage` (`webizen:place-intent`) Protocol

Parent pages on `dev.civics.au` and embedded Webizen frames communicate using structured JSON payloads typed with `type: "webizen:place-intent"`. Always validate `event.origin` on both sides before acting on a message.

### Host (`dev.civics.au`) → Iframe (`webizen.au`)

```js
const frame = document.getElementById("webizen-spatial-frame");
const TARGET_ORIGIN = "https://webizen.au";

// 1. Focus a zone or asset by Place URI or slug
frame.contentWindow.postMessage(
  {
    type: "webizen:place-intent",
    action: "focus-zone",
    placeUri: "qualia://spatial/webizen/cotter-corridor/skid-plant",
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
      // msg.spatialUri, msg.placeUri, msg.epoch, msg.embedMode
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
- `#webizen-explorer-bar` remains pinned at `top: 12px; left: 12px; right: 12px;` for Focus Switch (`Character` / `Car`), Character, Community Grounds, Lighting, and Regions.
- `#webizen-civics-inspector` renders the active Place URI, `.wex-epoch-bar` / `.wex-epoch-pill`, `.civics-stem-ok` / `.civics-stem-warn` STEM readiness indicators, and the `.civics-uri-row` (`Copy Place URI`) control.
- `#native-mode-bar` (`Observe` / `Walk` / `Drive` / `Fly` / X-Ray lenses) remains accessible along `bottom: 12px`.
- `#star-taxi-hud` auto-surfaces only when `M0` Heliosphere or an orbital trajectory is active.
