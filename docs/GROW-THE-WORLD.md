# Grow the World — Zero-Rust-Rebuild Operator Guide

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

`tooling/add_world_content.py` is the single CLI for extending the Webizen Open-World without recompiling Rust or editing `site/index.html`. Every command validates against Draft 2020-12 JSON Schemas (`schemas/open-world/`), pins SHA-256 digests, enforces Cloudflare Pages size caps, and checks human-rights licensing invariants.

---

## Hard Guardrails & Caps

- **Cloudflare Pages 25 MiB limit:** Every served file must stay strictly below `25 MiB` (`26,214,400` bytes); JSON schemas pin a `24 MiB` (`25,165,824` bytes) artifact ceiling.
- **Anti-monolith rule (> 8 MiB):** Raw copies from `eco-intent` or `poiesis` source monoliths above `8 MiB` are refused by default. Export split LODs or two-tier `.10d` v2 constituency chunks (`AREF`/`IOVR`/`INST`) via Synth (`synth_produce_present`) first.
- **1 km terrain tiles (< 4 MiB & < 0.05 m seams):** Each `.f32` / `.m64` tile chunk must stay `< 4 MiB` with adjacent N/S/E/W seam elevation delta `< 0.05 m`.
- **Consent-gated external GIS:** Any layer with `"scope": "external"` must set `"requires_consent": true`, `"default_enabled": false`, and non-empty `"attribution"`, `"licence"`, and `"host_disclosure"`.
- **Human-rights vocabulary & dignified Civics:** Always use human-rights agreement vocabulary (*human rights, human dignity, human agency, natural person, moral rights, Permissive Commons*) and never use prohibited S-word autonomy/supremacy terms. World packs must set `"non_violent": true`, include a `"not_real_world_advice_notice"`, avoid morality/worth scores or mandatory trauma disclosure, and keep Person, Community, and Project ledgers separated.

---

## Five Growth Paths (with Exact CLI Examples)

All mutating commands support `--dry-run` to validate and preview changes before writing.

### 1. Add Holographic `.10d` / `.hmc` Assets (`add-asset`)

Validates `10d\0` or `QBDL` headers, enforces `< 25 MiB` and the `8 MiB` `eco-intent`/`poiesis` anti-monolith check, computes SHA-256, and outputs or registers a pinned catalog entry:

```powershell
# Dry-run validate and SHA-256 pin an in-repo .10d asset
python tooling/add_world_content.py add-asset `
  --file production/cotter-drive/cotter-camp-shelter-360eb44a2d0e.10d `
  --dry-run

# Pin an external reviewed .10d asset into production/assets/ and a JSON catalog
python tooling/add_world_content.py add-asset `
  --file C:\path\to\reviewed-bench-lod0.10d `
  --id river-bench-lod0 `
  --title "Cotter River Bench (LOD0)" `
  --catalog data/ewm/assets-catalog.json
```

### 2. Add or Verify `1 km` Terrain & Road Tiles (`add-region`)

```powershell
# Verify existing Cotter/Woodland 1 km x 1 km grid (SHA-256, < 4 MiB, < 0.05 m seams, .q42)
python tooling/add_world_content.py add-region

# Validate a candidate region tile manifest (world-tile-index/v1) without writing
python tooling/add_world_content.py add-region `
  --file path/to/new-region-tiles.json `
  --dry-run

# Merge validated tiles & spawns into data/ewm/world-tiles.json
python tooling/add_world_content.py add-region `
  --file path/to/new-region-tiles.json
```

To rebuild the Cotter/Woodland baseline tiles from `production/cotter-drive/region.json`, pass `--rebuild-cotter` (delegates to `tooling/build_world_tiles.py`).

### 3. Add Consent-Gated Geospatial Layers (`add-layer`)

Appends a local `.q42`/Geo-RDF layer or an opt-in external OGC WMS/WMTS/XYZ or GeoSPARQL endpoint to `data/ewm/geospatial-layers.json`:

```powershell
# Dry-run validate a layer JSON descriptor
python tooling/add_world_content.py add-layer --file path/to/layer.json --dry-run

# Append (or pass --force to update an existing layer id)
python tooling/add_world_content.py add-layer --file path/to/layer.json
```

### 4. Add Multi-Rig Vehicles, Campers & Caravans (`add-vehicle`)

Validates a `vehicle-descriptor/v1` JSON (`solo-car`, `campervan`, `car-camper-trailer`, `4wd-caravan`, or `4wd-rooftop-tent`), pins any `.10d` asset SHA-256s, copies to `data/ewm/vehicles/<id>.json`, and registers it in `data/ewm/vehicles/vehicles-index.json`:

```powershell
python tooling/add_world_content.py add-vehicle --file path/to/my-rig.json --dry-run
python tooling/add_world_content.py add-vehicle --file path/to/my-rig.json
```

### 5. Add Semantic World Packs & Sync Discovery Index (`add-pack`, `sync-packs`)

Packs live under `data/ewm/packs/<id>/` with `pack.json` (`webizen.world-pack/v1`), optional `.n3`/`.ttl` (compiled via `adapters/qualiadb/q42_web.exe`), `.q42`, and `.vibe` logic. `sync-packs` updates `data/ewm/packs-index.json`, which `site/world/journal-ui.js` loads automatically on boot:

```powershell
# Compile .n3 -> .q42, pin SHA-256s, validate schema, and dry-run
python tooling/add_world_content.py add-pack --pack-dir path/to/my-pack --compile-n3 --dry-run

# Install pack into data/ewm/packs/<id>/ and refresh data/ewm/packs-index.json
python tooling/add_world_content.py add-pack --pack-dir path/to/my-pack --compile-n3

# Re-scan all packs under data/ewm/packs/*/pack.json and regenerate packs-index.json
python tooling/add_world_content.py sync-packs
```

---

## Zero-Rebuild Verification Workflow

Run these checks after any content addition (no `cargo build` or Rust changes required):

```powershell
# 1. Full open-world integrity check (schemas, tiles, seams, layers, vehicles, packs, .q42)
python tooling/add_world_content.py check-all

# 2. Direct schema + bridge contract check
python tooling/validate_open_world_schemas.py

# 3. Direct tile seam & Q42 check
python tooling/build_world_tiles.py --check
```

If any JavaScript file in `site/world/` is touched in a separate task, also verify syntax with `node --check site/world/<file>.js`.
