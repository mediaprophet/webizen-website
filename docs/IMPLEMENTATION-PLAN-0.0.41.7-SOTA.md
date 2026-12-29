# Webizen Website `0.0.41.7` — Cross-Repository State-of-the-Art Implementation Plan

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Preserving the moral and material interests of the author (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), human dignity, human agency, natural persons, sanctuary/selfhood, and Permissive Commons interoperability.

---

## 0. Companion Specification, Baseline SHAs & Non-Negotiable Operating Rules

This implementation plan turns every requirement, regression fix, upstream library defect, shader bug, asset realism failure, and anti-mock enforcement rule in [`docs/MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md`](MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md) into an executable, disjointly owned, cross-repository engineering schedule.

### 0.1 Pinned `0.0.41.7` Starting Baseline

| Repository | Branch | Pinned Commit SHA | Role in This Plan |
|---|---|---|---|
| `mediaprophet/license` | `0.0.41.7` | `f77bd0fee` | Rights & remuneration ontologies (`rights-instrument-model.ttl`) |
| `mediaprophet/anvil` | `0.0.41.7` | `821d20ff1` | `#![no_std]` hardware profiles (`H0`–`H6`), `hmc_streaming`, `p64_residency`, `maturity_gate` |
| `mediaprophet/etalon` | `0.0.41.7` | `e0f119916` | `etalon-render`, `etalon-wgsl-forge`, `etalon-sim`, `etalon-wasm`, `etalon-inference-kernel`, `prism` |
| `mediaprophet/qualiaDB` | `0.0.41.7` | `e72f772b3` | `qualia-core-db` (`portal`), `webizen-render`, `qualia-geospatial`, `qualia-p64-runtime`, `hmc-kit`, `qualia-audio`, `qualia-qdnf` |
| `mediaprophet/hypermedia-production` | `0.0.41.7` | `8a4e88217` | `asset-production-vibe`, `geodesy-spatial-analysis`, `locus-geospatial-codecs`, `terrain-erosion-solvers`, `biosphere-authoring-forge` |
| `mediaprophet/synth` | `0.0.41.7` | `07ff7b3b5` | `qprod`, `cook-dag`, `upgrade-assets`, `build-cotter-watercourse`, `auto-realism`, `hero-materials`, `convert-3d`, `synth-p64-forge`, `h6-master-export` |
| `mediaprophet/poet` | `0.0.41.7` | `084456543` | `poet-aether-ui` unified authoring interface |
| `mediaprophet/wellfair` | `0.0.41.7` | `3b5f4d65a` | `wellfair-core-q42` native fiduciary/welfare Qap |
| `mediaprophet/Aether` | `0.0.41.7` | `7d159eae5` | Native RSX/GUI toolkit (Qualia-native) |
| `mediaprophet/cooperative-projects` | `0.0.41.7` | `63416b2aa` | Cooperative Projects Qap |
| `mediaprophet/webizen-website` | `0.0.41.7` | `c0dd9b056` | Browser WASM spatial runtime (`native/world-host`), `data-pack-builder`, `site/`, `tooling/` |

### 0.2 Non-Negotiable Execution Rules

1. **Zero-Mock & Full-Implementation Mandate (`ENF-01`–`ENF-12`):** No mocks, stubs, synthetic proxy meshes, source-string grep tests, Python twin fakes, `page.route()` monkey-patching, `sha256: ""` bypasses, silent `Ok(false)` texture degradation, or concept-art-as-headed-evidence substitutions are permitted as deliverables or test passes. Stripping mocks in Wave 0 (`SOTA-00`) is **only** the prerequisite that eliminates false green signals by replacing fake/grepped tests with real failing acceptance tests against compiled Rust/WASM/browser/live HTTP servers. **Waves 1–5 MUST fully implement every missing feature, shader pass, codec, physics/navigation solver, real asset, and underlying morphism engine** until every acceptance test turns genuinely green — **zero permanent `MorphismNotImplemented` stubs, zero quarantined feature bail-outs, and zero deferred placeholders.** Every claimed completion requires real compiled execution and rendered/binary evidence.
2. **Coordinator + Disjoint Worker Ownership:** Parallel subagents within a wave own strictly disjoint files or crates. One coordinator owns shared `Cargo.toml`, `Cargo.lock`, `[patch]` tables, cross-repo pin updates, and serial `cargo` invocations per workspace so locks never contend.
3. **Module & Licensing Hygiene:**
   - New or refactored Rust modules must be directory-backed and `< 500` lines per `.rs` file.
   - Qualia-owned `.rs` files carry the line-1 header `// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0`. Upstream MIT/Apache-2.0 notices stay intact where required (e.g., `etalon-inference-kernel/src/lib.rs`).
   - Core `#![no_std]` and `#![forbid(unsafe_code)]` crates preserve their guarantees and compile cleanly on `wasm32-unknown-unknown --no-default-features`.
   - Use human-rights authorship vocabulary (human rights, human dignity, human agency, natural person, moral rights, sanctuary/selfhood, Permissive Commons) and avoid legacy top-class/equality ontology terms or trademark leaks in asset/catalog identifiers.
   - Enforce the No-ASCII Policy on new textual manifests/ontologies (UTF-8/UTF-16) and deterministic CBOR/CBOR-LD binary sections inside `.10d`/`.q42`.
4. **Windows / PowerShell 5.1 & Synth Build Safety:**
   - Every shell verification command in this plan uses Windows PowerShell 5.1 syntax (`;` and `$LASTEXITCODE`, never `&&` or `||`; regex `-match '^\?\?'` rather than wildcard `-like '??*'`).
   - **Never** rebuild `c:\github\synth\target` or `c:\github\synth\target-studio`, and never kill live MCP child processes. Always set `$env:CARGO_TARGET_DIR = 'c:\github\synth\target-0417'` for `synth` builds and tests.
   - Never run unrequested `git commit` or `git push`; when explicitly authorized, push in strict DAG order with **zero** `Co-authored-by` trailers.
5. **Separate Human Visual Acceptance (`art_approval`):** Automated CI, binary verifiers, and Playwright pixel-diff gates prove technical execution only. They never self-award `art_approval`. Timothy reviews live desktop WebGPU, desktop WebGL2, and mobile captures at explicit Human Gates (`HG-1` through `HG-4`).
6. **Documentation vs. Execution Scope:** This document is a plan only. Source edits, builds, asset migrations, and pushes begin only when Timothy authorizes the corresponding wave.

### 0.3 Two-Track Execution Model (Track A: Overnight Cloud vs. Track B: Morning Local)

To support an **unattended overnight cloud session** that has access **only** to the `mediaprophet/*` GitHub repositories (and **not** local `eco-intent` or `poiesis` asset folders), execution is split cleanly into two tracks:

| Track | Environment & Available Repos | Scope |
|---|---|---|
| **Track A — Overnight Cloud** | Cloud runner (typically Linux/bash; translate PowerShell snippets to POSIX shell, keeping an isolated `CARGO_TARGET_DIR` for `synth`). Repos: `mediaprophet/{license, anvil, etalon, qualiaDB, hypermedia-production, synth, poet, wellfair, Aether, cooperative-projects, webizen-website}` on branch `0.0.41.7`. | **Waves 0–4 + Wave 5A:** `SOTA-00`, `SOTA-01A`–`01D`, `SOTA-02A`, `SOTA-02B`, `SOTA-02C-1`–`02C-3`, `SOTA-02D`, `SOTA-03`–`SOTA-10`, `SOTA-12`, `SOTA-13A`, `SOTA-14A`. Zero dependency on `eco-intent` / `poiesis` asset folders. |
| **Track B — Morning Local** | Local workstation with `c:\github\eco-intent` (220 repos), `c:\github\poiesis` (204 repos), local GIS cache / R2 credentials, and live display for Timothy's review. | **Wave 5B + Human Sign-Off:** `SOTA-11` (hero asset realism re-authoring using Track A's new `synth`/`hypermedia-production` pipelines), `SOTA-13B` (424-repo batch corpus migration + cartridge re-sealing), `SOTA-14B` (final external `VerifiedSha256` digests across all 19 sites + R2 upload + live multi-mirror failover), and **`HG-1`–`HG-4` / `CP-5B`**. |

**Track A Mandatory Per-Wave Dependency & Adversarial Audit Protocol (`Gate A0` → `CP-1` → `CP-2` → `CP-3` → `CP-4` → `CP-5A`):**
1. **Coordinator Dependency Verification:** At the end of every wave, run serial workspace checks (`cargo check --target wasm32-unknown-unknown`, `cargo test` with `running > 0 tests`, WASM build, binary/Playwright verifiers) confirming cross-repo contracts before the next wave consumes them.
2. **Independent Read-Only Adversarial Audits:** Dispatch distinct read-only adversarial workers (Red-Team Functional/Anti-Mock Auditor + Hygiene/Invariant Auditor + Visual/Binary Auditor for Waves 2–5A) inspecting actual implementation bodies and live test outputs.
3. **`MAJOR = 0` Remediation Loop:** Any `MAJOR` finding triggers an immediate targeted fix + re-audit. Track A **never** advances to the next wave until **all** adversarial auditors sign off with `MAJOR = 0`.
4. **Overnight Capture Bundle (Never Self-Awarded `art_approval`):** Save live WebGPU, WebGL2, and mobile screenshots plus JSON receipts into `artifacts/overnight-review/wave-<N>/` for Timothy's morning inspection (`HG-1`–`HG-3`).

> **Cloud Prerequisite:** `docs/MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md` and `docs/IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md` must be committed and pushed to `origin/0.0.41.7` in `mediaprophet/webizen-website` before launching the cloud session so the cloud workspace can read both specifications directly.

---

## 1. Cross-Repository Dependency DAG & 6-Wave Execution Schedule

```mermaid
flowchart TD
    subgraph TA["Track A — Overnight Cloud (mediaprophet/* repos ONLY)"]
        W0["Wave 0: SOTA-00 (Anti-Mock & Real Failing Tests)"]
        GA0["Gate A0: Dep + Adversarial MAJOR=0"]
        subgraph W1["Wave 1: Parallel Upstream Full Implementations"]
            S01A["SOTA-01A (etalon shaders, IBL, AgX)"]
            S01B["SOTA-01B (qualiaDB PortalGpu passes)"]
            S01C["SOTA-01C (QualiaPortal slots & SKL2 GPU)"]
            S01D["SOTA-01D (qualia-geospatial WASM & geo_viewport GPU)"]
            S02A["SOTA-02A (etalon-sim quad_bvh64 & NavMesh)"]
            S02B["SOTA-02B (locus-geospatial-codecs & real DEM water)"]
            S02C1["SOTA-02C-1 (Geodesy/Earth/Urban 13a-13b Real Engines)"]
            S02C2["SOTA-02C-2 (Imaging/3D/Rig/VFX/Audio/CAD Vol2 Real Engines)"]
            S02C3["SOTA-02C-3 (LifeSci/Physics/Math/Fab 14-16 & Phase 3 HMC)"]
            S02D["SOTA-02D (synth auto-realism & Deflate ZIP)"]
        end
        CP1["CP-1: Upstream Dep + Adversarial MAJOR=0"]
        subgraph W2["Wave 2: webizen-website Core, Parity & UX"]
            S03["SOTA-03 (Incremental Streaming, Worker & Lean Boot)"]
            S04["SOTA-04 (Anvil Tiering, GPU Cull, Audio & Telemetry)"]
            S05["SOTA-05 (Recovery, Controls, Chrome & Live Vibe/Q42)"]
        end
        CP2["CP-2: Dep + Adversarial MAJOR=0 + Overnight HG-1 Captures"]
        subgraph W3["Wave 3: Planetary Earth, GIS, Hydrology & Sky"]
            S06["SOTA-06 (Single Cotter Datum & True Floating Origin)"]
            S07["SOTA-07 (GPU CDLOD, 8-Tile DEM & Multi-Region GIS)"]
            S08["SOTA-08 (Hydrology, Terrain Splats & Ephemeris Sky)"]
        end
        CP3["CP-3: Dep + Adversarial MAJOR=0 + Overnight HG-2 Captures"]
        subgraph W4["Wave 4: 64 Hz Physics, Vehicles, Camera & SKL2"]
            S09["SOTA-09 (etalon-sim Physics, Vehicles & CameraDirector)"]
            S10["SOTA-10 (Live SKL2, 13/13 IK, Ethology & Real X-Ray)"]
        end
        CP4["CP-4: Dep + Adversarial MAJOR=0 + Overnight HG-3 Captures"]
        subgraph W5A["Wave 5A: Engine Tooling, Federation Code & Cleanup"]
            S12["SOTA-12 (Slim Wire .10d & AREF/IOVR/INST)"]
            S13A["SOTA-13A (qprod Gates, Packer Retire & Verifier)"]
            S14A["SOTA-14A (hmc-kit/QDNF Code, Worker Config & Cleanup)"]
        end
        CP5A["CP-5A: Cloud Track Complete (Adversarial MAJOR=0)"]
    end

    subgraph TB["Track B — Morning Local (eco-intent + poiesis + Human Sign-Off)"]
        S11["SOTA-11 (Flagship Hero Asset Realism Overhaul)"]
        S13B["SOTA-13B (424-Repo Corpus Migration & Cartridge Re-Seal)"]
        S14B["SOTA-14B (Final External VerifiedSha256, R2 & Failover)"]
        CP5B["CP-5B & HG-1..HG-4: Human Visual Sign-Off & Final Push"]
    end

    W0 --> GA0
    GA0 --> S01A
    GA0 --> S01B
    GA0 --> S01C
    GA0 --> S01D
    GA0 --> S02A
    GA0 --> S02B
    GA0 --> S02C1
    GA0 --> S02C2
    GA0 --> S02C3
    GA0 --> S02D
    S01A --> CP1
    S01B --> CP1
    S01C --> CP1
    S01D --> CP1
    S02A --> CP1
    S02B --> CP1
    S02C1 --> CP1
    S02C2 --> CP1
    S02C3 --> CP1
    S02D --> CP1
    CP1 --> S03
    CP1 --> S04
    CP1 --> S05
    S03 --> CP2
    S04 --> CP2
    S05 --> CP2
    CP2 --> S06
    S06 --> S07
    S06 --> S08
    S07 --> CP3
    S08 --> CP3
    CP3 --> S09
    CP3 --> S10
    S09 --> CP4
    S10 --> CP4
    CP4 --> S12
    CP4 --> S13A
    CP4 --> S14A
    S12 --> CP5A
    S13A --> CP5A
    S14A --> CP5A
    CP5A --> S11
    S11 --> S13B
    S13B --> S14B
    S14B --> CP5B
```

### 1.1 Wave Summary Table

| Wave | Track | Packets | Parallelism | Target Repos | Blocking Exit Gate |
|---|---|---|---|---|---|
| **Wave 0** | Track A (Cloud) | `SOTA-00` | Single packet (1 owner) | `webizen-website` | **`Gate A0`**: Zero-Mock CI Gate (`ENF-01`–`ENF-12`) + Adversarial `MAJOR = 0` |
| **Wave 1** | Track A (Cloud) | `SOTA-01A`–`SOTA-01D`, `SOTA-02A`, `SOTA-02B`, `SOTA-02C-1`–`SOTA-02C-3`, `SOTA-02D` | 10 disjoint parallel workers (serial Cargo per repo via coordinator) | `etalon`, `qualiaDB`, `hypermedia-production`, `synth` | **`CP-1`**: All upstream unit, shader, codec, real morphism engine, `wasm32`, real-data tests + Adversarial `MAJOR = 0` |
| **Wave 2** | Track A (Cloud) | `SOTA-03`, `SOTA-04`, `SOTA-05` | `SOTA-03` first (Cargo wiring), then `SOTA-04` + `SOTA-05` in parallel on disjoint modules | `webizen-website` | **`CP-2`** (saves overnight `HG-1` captures): daylight boot, WebGPU/WebGL2 parity, `Q`/`E`/Right-Drag, `device.lost`, `<= 4 MiB` Brotli WASM + Adversarial `MAJOR = 0` |
| **Wave 3** | Track A (Cloud) | `SOTA-06`, then `SOTA-07` + `SOTA-08` | `SOTA-06` spine first; `SOTA-07` + `SOTA-08` in parallel | `webizen-website`, `data-pack-builder` | **`CP-3`** (saves overnight `HG-2` captures): `0 m` Cotter datum drift, `< 1 mm` rebase @ `> 50 km`, 4 real WGS84 places, flowing DEM water & sky + Adversarial `MAJOR = 0` |
| **Wave 4** | Track A (Cloud) | `SOTA-09`, `SOTA-10` | 2 disjoint parallel workers (physics/camera vs. rigging/ethology/anatomy) | `webizen-website` | **`CP-4`** (saves overnight `HG-3` captures): 64 Hz slide/cliff/bridge/buoyancy, 5-rig driving/dismount, `>= 50` `SKL2` @ 60 FPS, ethology, real X-Ray + Adversarial `MAJOR = 0` |
| **Wave 5A** | Track A (Cloud) | `SOTA-12`, `SOTA-13A`, `SOTA-14A` | Parallel by repo/module | `hypermedia-production`, `synth`, `webizen-website` | **`CP-5A`**: Wire overhead `<= 15%`, `AREF`/`IOVR`/`INST`, `qprod` gate scripts, federation/Worker code, cleanup + Adversarial `MAJOR = 0` |
| **Wave 5B** | Track B (Local) | `SOTA-11`, then `SOTA-13B` + `SOTA-14B` | Asset domain batches -> corpus migration -> R2/digests | `eco-intent`, `poiesis`, `synth`, `webizen-website` | **`CP-5B` & `HG-1`–`HG-4`**: Hero assets pass binary realism gates, `429/429` `ns.civics.au`, `0` `sha256: ""` globally, live R2/Merkle failover, Timothy `art_approval` |

---

## 2. Detailed Packet-by-Packet Implementation Specifications

---

### `SOTA-00` — Anti-Mock & CI Gate Purge (Wave 0)

- **Closes IDs:** `SKIRT-01`–`SKIRT-12`, `MOCK-01`–`MOCK-03`, `GATE-01`–`GATE-09`, `ENF-01`–`ENF-12`, `REQ-GOV-04`, `REQ-DECENT-01` (type-level foundation).
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `tests/ewm/_rust_src.py` and `tests/ewm/**` (quarantine/retire behavioral greps and fake twins)
  - `tests/ewm/space-camp/test_board.py`, `test_closeout.py`, `test_cosmos_starman.py`
  - `evidence/space-camp/headed/**` (move copied concept JPEGs to `evidence/space-camp/refs-non-headed/` with explicit disclaimer README)
  - `tests/ewm-v2/verify_dual_backend.mjs`
  - `tests/open-world/verify_open_world.mjs`
  - `tests/integration/fallbacks.cjs`, `tests/lab/verify-runners.cjs`
  - `tooling/validate_open_world_schemas.py`
  - `tooling/native-host/receipt.py`
  - `native/world-host/src/runtime/verified_digest.rs` (new `< 100` LOC module) and `native/world-host/src/runtime/world_grid/tests.rs`
  - `tooling/ci/anti_mock_gate.py` (new single fail-closed CI gate script)
- **Exact Engineering Changes:**
  1. Retire `tests/ewm/_rust_src.py` behavioral assertions across `SKIRT-01`–`SKIRT-11`: move legacy grep scripts to `tests/quarantine-retired-greps/` outside pytest discovery (audit trail only — **never** an abandoned feature). Replace every retired behavioral grep and mock `BaseHTTPRequestHandler` check with a **real failing test targeting compiled Rust, WASM, or the live `tooling/world_server.py` HTTP server** that **must** turn green once Waves 1–5 implement the real solution. Remove the silent `if STARMAN_DID not in subjects: return` backdoors in `test_cosmos_starman.py`.
  2. Retire Python fake `TaxiSession` (`MOCK-01`) and fabricated `copy_headed_stills()`/`closeout.q42` writer (`MOCK-02`, `MOCK-03`). Move pre-generated JPEGs out of `evidence/space-camp/headed/`. Replace them with a **real failing Rust integration test invoking compiled `SpaceTaxiSession`** and real live browser capture checks that **must** pass once the real runtime/driving/evidence paths are completed in `SOTA-09` and `SOTA-13A`/`SOTA-13B`. Remove tautological `ident["bytes"] == 25227385 or ident["bytes"] > 1_000_000`.
  3. Replace `native/world-host/src/runtime/world_grid/tests.rs:41-45` dead string assertions (`SKIRT-12`) with real `prism` parse/validate compilation tests on the actual shader source compiled by `PortalGpu` (landing full runtime pass in `SOTA-01B`/`SOTA-04`).
  4. Rewrite `tests/ewm-v2/verify_dual_backend.mjs` (`GATE-01`):
     - Require non-zero assertions (`assertions_passed >= 1`), emit JSON receipt, exit `1` on any console error, uncaught page error, HTTP `>= 400`, or missing backend match (`selected_backend === requested_backend`).
     - Run **both** WebGPU and WebGL2 explicitly (no silent WebGPU fallback masquerading as WebGL2 as in `GATE-02`).
     - Capture before/after canvas PNGs and assert non-uniform framebuffer + `diff_ratio >= threshold` after camera/vehicle input + `afterEvicted > beforeEvicted` on LRU eviction (`GATE-04`).
  5. Rewrite `tests/open-world/verify_open_world.mjs` (`GATE-05`): delete all `page.route()` monkey-patching of `/world/touch-controls.js` (and ban `page.route()` rewriting of any shipped asset); test **both** WebGPU and WebGL2; assert pixel displacement, not only `window.__webizenVehicleState`.
  6. Fix `tests/integration/fallbacks.cjs` and `tests/lab/verify-runners.cjs` (`GATE-06`) to assert real outcomes and exit non-zero on `result.logic.failed > 0` or `result.wasm.failed > 0`.
  7. Fix `tooling/validate_open_world_schemas.py:78-83,100-108` (`GATE-07`): remove `except ImportError: pass` so missing `jsonschema` exits non-zero.
  8. Fix `tooling/native-host/receipt.py:124-156` (`GATE-08`): reject `--local-preview` for release/gate receipts, enforce `etalon_head == expected` and `len(raw_resolved) == 24`, hash the actual served `.wasm` bytes, and fail loudly on any static file `>= 25 MiB` instead of silently deleting it.
  9. Add `VerifiedSha256(NonZeroBytes32)` in `native/world-host/src/runtime/verified_digest.rs` rejecting all-zero or empty digests at construction (`ENF-07`). Note: full migration of all 19 `sha256: String::new()` call sites completes in `SOTA-14A` (in-repo) and `SOTA-14B` (external assets) (`anti_mock_gate.py` tracks the exact remaining count monotonically downward, never increasing, hitting `0` at `SOTA-14B`).
  10. Add `tooling/ci/anti_mock_gate.py`:
      - Fails if `cargo test` output contains `running 0 tests` (`ENF-02`, `GATE-03`).
      - Fails on any `page.route()` rewrite of shipped assets (`ENF-04`), concept JPEGs inside `evidence/*/headed/` (`ENF-06`), `tests/ewm/_rust_src.py` imported by active pytest files (`ENF-01`), forbidden vocabulary, or `C:\github\` / `Timeline.json` leaks (`REQ-DECENT-03`).
      - Audits `docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md` (`GATE-09`) — flags every `[x]` lacking a linked machine-verifier receipt as `[ ] (unverified — pending SOTA-13)`.
- **Verification (PowerShell 5.1):**
  - `python tooling/ci/anti_mock_gate.py --strict-wave0; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `python tooling/validate_open_world_schemas.py; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Negative test: temporarily run `validate_open_world_schemas.py` with `jsonschema` shadowed in `PYTHONPATH` -> must exit non-zero.
  - Negative test: run `anti_mock_gate.py` against a synthetic log containing `running 0 tests` -> must exit non-zero.
- **Pitfalls & Re-plan Triggers:** If `native/world-host` still carries crate-level `#![cfg(target_arch = "wasm32")]`, list the exact modules needing `#[cfg]` narrowing for host-side `cargo test` so pure domain tests execute `> 0` tests on x86_64/Windows rather than silently passing `0`.

---

### `SOTA-01A` — `etalon` Shader, WebGL2 Parity, IBL & AgX Punchy Fixes (Wave 1)

- **Closes IDs:** `SHD-01`, `SHD-02`, `SHD-04`, `SHD-05`, `SHD-06` (shader half), `SHD-10` (shader half), `SHD-11` (shader half), `SHD-12`, `REQ-RENDER-02`, `REQ-RIG-01` (shader half).
- **Owning Repo & Disjoint Files (`etalon`):**
  - `crates/etalon-render/src/shaders/mesh_webgl2_fast.wgsl`
  - `crates/etalon-render/src/shaders/mesh.wgsl`
  - `crates/etalon-render/src/shaders/terrain.wgsl`
  - `crates/etalon-render/src/shaders/sky.wgsl` and `water.wgsl` (SDR gamma output guard only)
  - `crates/etalon-render/src/shaders/bloom.wgsl`
  - `crates/etalon-render/src/shaders/temporal_output.wgsl`
  - `crates/etalon-render/src/ibl_cubemap_gpu.rs`
  - `crates/etalon-render/src/skeletal/gpu_skin_uniform.rs`
  - `crates/etalon-render/src/prism_webgl2/` (expose runtime compilation helper)
- **Exact Engineering Changes:**
  1. **`mesh_webgl2_fast.wgsl` (`SHD-04`, `SHD-06`, `REQ-RIG-01`):**
     - Restore dual-quaternion GPU skinning & morph target offsets (currently zeroed at lines 231, 250) sampling from an `RGBA32F` bone palette texture (`>= 2,048` active joints without hitting the 128-joint UBO ceiling).
     - Call `gl_linear_to_srgb()` before writing non-sRGB SDR swapchains (`lines 264, 421`), and add the identical conditional `u_encode_srgb` guard to `sky.wgsl` and `water.wgsl` under SDR bypass.
     - Upgrade 1-tap 2-cascade shadow sampling to 4-tap Vogel-disk PCF with slope-scaled bias.
     - Bind and sample BRDF LUT, AO, normal map (`role=1`), and ORM (`role=2`), plus clustered/bounded local point/spot lights.
  2. **`mesh.wgsl` & `terrain.wgsl` (`SHD-01`, `SHD-02`, `SHD-11`, `SHD-12`):**
     - Remove double-counted ambient (`environment_radiance + ambient`) so key-to-fill contrast ratio measures `>= 5:1` under default midday sun.
     - Attenuate grazing Fresnel by `(1.0 - roughness)^2` (multi-scattering compensation) so matte bark/terrain never displays plastic rim sheen.
     - Replace scalar `sun_int` white `(1,1,1)` multiply (`mesh.wgsl:1255,1658`; `terrain.wgsl:856,868`) with Planck/blackbody solar chromaticity derived from solar elevation angle (warm golden hour, neutral midday, cool twilight).
     - Fix `roughness * orm.g` squaring (`SHD-12`): when an ORM texture is bound and factor validation passes, treat `orm.g` directly (unit factor `1.0`) rather than multiplying authored roughness by itself; emit a clear debug-mode diagnostic when non-unit material factors multiply bound textures.
     - Ensure `is_foliage` (`mesh.wgsl:1278`) activates PROSPECT-D subsurface scattering, canopy AO, and cuticular wax sheen cleanly when `op=1` or foliage flag bits are set.
  3. **`bloom.wgsl` & `temporal_output.wgsl` (`SHD-10`):**
     - Fix `bloom.wgsl:60-63` double-threshold bug (test pre-threshold luminance, not `luminance(bright)` against `threshold`).
     - Set **AgX Punchy** as the default Tier-A tone-mapping curve in `temporal_output.wgsl:29-46` (eliminating `pbr_neutral_v1` `-0.04` linear dark-foliage crush), retaining `pbr_neutral_v1` only as an explicit opt-in look profile.
  4. **`ibl_cubemap_gpu.rs` & `prism_webgl2` (`SHD-05`):**
     - Verify `upload_cubemaps_cpu_fallback` (`lines 397-465`) generates valid non-zero prefiltered specular mip chains + diffuse irradiance SH/cubemaps matching GPU compute parity within tolerance, callable from `qualiaDB`'s `render_frame_hdr.rs`.
     - Expose a public safe runtime helper in `prism_webgl2` for compiling WGSL to GLSL ES 300 + `RGBA32UI` storage-buffer emulation when WebGL2 is selected.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\etalon; cargo clippy -p etalon-render --all-targets; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p etalon-render --lib; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Add & run `prism` `ValidationFlags::all()` unit tests covering `mesh_webgl2_fast.wgsl`, `mesh.wgsl`, `terrain.wgsl`, `bloom.wgsl`, `temporal_output.wgsl`, `sky.wgsl`, `water.wgsl`, plus golden-value luminance assertions verifying key-to-fill `>= 5:1` and non-zero `upload_cubemaps_cpu_fallback` texels.
- **Pitfalls & Re-plan Triggers:** Keep `prism` WebGPU + WebGL2 GLSL ES 300 translation passing without `f16`/unsupported extensions; do not modify `etalon-core` safety validation boundaries without updating `etalon-core` tests.

---

### `SOTA-01B` — `qualiaDB` `PortalGpu` Pass, Texture, Water, Fog, Wind, SVT, HZB & MSAA Fixes (Wave 1)

- **Closes IDs:** `SHD-03`, `SHD-05` (caller), `SHD-06` (texture/pipeline half), `SHD-09`, `SHD-10` (caller), `REQ-RENDER-02`, `REQ-RENDER-05`.
- **Owning Repo & Disjoint Files (`qualiaDB`):**
  - `crates/qualia-core-db/src/render/portal/gpu/render_frame.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/render_frame_hdr.rs`
  - `crates/qualia-core-db/src/render/portal/texture_upload.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/water.rs` and `water_geometry.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/volumetric_fog.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/wind_field.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/svt.rs` and `svt_feedback.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/indirect_slab_pipelines.rs` and `indirect_slab_record.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/material_pipelines.rs` and `init_pipelines.rs`
  - `crates/qualia-core-db/src/render/portal/gpu/holograph.rs` (remove redundant unused `HolographicPipelineGpu` allocation)
  - Note: coordinate `etalon-render::texture_codec/svt_pyramid.rs` KTX2/BC7/ASTC support with `SOTA-01A` owner if editing `etalon`.
- **Exact Engineering Changes:**
  1. **`render_frame.rs` & `render_frame_hdr.rs`:**
     - When `emulated_storage_backend` is true (`render_frame_hdr.rs:78-85`), call `IblCubemapGenerator::upload_cubemaps_cpu_fallback` once per sky change instead of leaving black cubemaps (`SHD-05`).
     - Run the Bloom pass even when `temporal_recorded == true` (`render_frame.rs:299-316`, `SHD-10`).
     - Stop gutting `low_power_wasm_sdr` (`render_frame.rs:213-220`): keep shadows (`1024² × 2` Vogel PCF), normal/ORM textures, IBL, fog/haze, skinning, and sRGB output active on WebGL2 and integrated GPUs.
  2. **`portal/texture_upload.rs` (`SHD-06`, `REQ-RENDER-05`):**
     - Replace the hardcoded `512 px` cap (`line 16`) with the active `AnvilHwProfile` tier cap (`512` H0, `1024` H1–H3, `2048` H4–H5, `4096` H6).
     - Upload `role=1` (normal) and `role=2` (ORM) textures into proper `Rgba8Unorm` (linear!) GPU views instead of dropping them with `Ok(true)`.
     - Decode/transcode KTX2 (UASTC/ETC1S -> BC7/ASTC/ETC2/RGBA8 per adapter features) instead of returning `Ok(false)`. Return explicit `Err(...)` on unsupported/corrupt texture digests so callers cannot silently degrade to flat colors.
  3. **`gpu/water.rs` & `water_geometry.rs` (`SHD-03`):**
     - Split frame rendering into: (a) opaque + alpha-tested scene pass -> (b) copy opaque color + depth textures -> (c) water pass binding those real textures and setting `viewport[3] = 1.0` (never `1×1` dummy textures or `viewport[3] = 0.0`).
  4. **`volumetric_fog.rs`:**
     - Fix `apply_tier()` (`line 264`): set `self.enabled = tier.enable_volumetric_fog` instead of only modifying params when `self.enabled` is already true.
     - Populate `plume_tex` (`4×4×4` or tier-sized 3D tex, `lines 206-218`) from real atmospheric/emitted plume sources (or clear to physical ambient scatter density rather than uninitialized dead texture).
  5. **`wind_field.rs`:**
     - Expose the `wind_grid_buf` bind-group entry and bind it inside foliage (`mesh.wgsl`), grass (`biome_grass.wgsl`), and fog shaders so `cs_update_wind_field` genuinely drives canopy/grass/plume advection (eliminating theater compute dispatch).
  6. **`svt.rs` & `svt_feedback.rs`:**
     - Replace the `wasm32` `Ok(Vec::new())` stub (`svt_feedback.rs:285-296`) with a non-blocking 2-frame ring-buffered `map_async` GPU feedback readback (and remove synchronous `device.poll(wait_indefinitely)` + `rx.recv()` stalls on native `lines 265-278`).
     - Support compressed KTX2/BC7/ASTC tiles inside the SVT pyramid (removing uncompressed RGBA8-only restriction).
  7. **`indirect_slab_pipelines.rs` & `indirect_slab_record.rs`:**
     - Replace CPU software-rasterized HZB (`341-383`) with a GPU compute mip pyramid reducing the real depth attachment (Reverse-Z min/max conservative reduction).
     - Replace the per-slot `draw_indexed_indirect` loop (`199-219`) with `multi_draw_indexed_indirect` when supported (falling back to compact batched draws only on WebGL2/adapters lacking MDI).
  8. **`material_pipelines.rs` & `init_pipelines.rs` (`SHD-09`):**
     - Enable `4×` MSAA + `alpha_to_coverage_enabled: true` for `OpacityMode::Mask` foliage on supported tiers (resolving cleanly when TAA is disabled).
     - Set `cull_mode: Some(Face::Back)` for closed opaque meshes; keep `cull_mode: None` strictly for `ds=true` leaf cards, cloth, and thin open sheets.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\qualiaDB; cargo check -p qualia-core-db --target wasm32-unknown-unknown --no-default-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p qualia-core-db --lib render::portal; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Add targeted unit tests proving: `role=1`/`role=2` upload errors on invalid bytes (never `Ok(true)` drop), `volumetric_fog.apply_tier()` flips `enabled = true`, `water` bind group references non-1×1 textures when scene copy is attached, and `svt_feedback` drains asynchronously without blocking.
- **Pitfalls & Re-plan Triggers:** WebGL2 lacks compute shaders and `multi_draw_indexed_indirect`; keep the GPU HZB compute pass behind adapter feature detection with a clean frustum-cull fallback rather than CPU depth software rasterization.

---

### `SOTA-01C` — `QualiaPortal` Incremental GPU Residency & Live `SKL2` GPU Skinning (Wave 1)

- **Closes IDs:** `REQ-RENDER-01`, `REQ-RIG-01`, `REQ-EARTH-02` (engine purity).
- **Owning Repo & Disjoint Files (`qualiaDB`):**
  - `crates/qualia-core-db/src/render/portal/scene_loader.rs` (currently 1–100+ containing `load_body_organs_colored` Cotter hacks!)
  - `crates/qualia-core-db/src/render/portal/slot_residency.rs` (new `< 400` LOC module)
  - `crates/qualia-core-db/src/render/portal/skinning.rs`
  - `crates/qualia-core-db/src/render/portal/scene_mesh.rs`
  - `crates/qualia-core-db/src/render/portal/mod.rs` (thin export wiring only — coordinate with `SOTA-01B`)
- **Exact Engineering Changes:**
  1. **Incremental `O(delta)` GPU Asset Slots (`scene_loader.rs`, `slot_residency.rs`):**
     - Implement `add_asset_slot(slot_id, encoded_10d_or_mesh) -> Result<AssetSlotHandle, PortalError>`, `swap_asset_lod(slot_id, new_lod) -> Result<(), PortalError>`, `remove_asset_slot(slot_id) -> bool`, and `set_slot_instances(slot_id, transforms)` updating ONLY that slot's vertex/index/material/instance ranges and keeping every other slot's GPU buffers and skeletal animation players untouched.
     - Keep `load_body_from_qualia_bundle_mixed` only as a thin batch convenience calling `add_asset_slot` per organ, and **purge Cotter-specific hacks** (`if id == "cotter-bend-roads"` at `scene_loader.rs:50`, `recolor_monochrome_eucalyptus_span` at `scene_loader.rs:58`) from QualiaDB core (move any asset-specific fix into `SOTA-11` real asset authoring).
     - Return structured residency metrics (`slots_added`, `slots_swapped`, `slots_evicted`, `resident_bytes`, `last_op_bytes_uploaded`) so `evictLru()` telemetry reports actual GPU buffer drops (`ENF-08`).
  2. **Live `SKL2` GPU Skinning `>= 2,048` Joints (`skinning.rs`, `scene_mesh.rs:607-621`):**
     - Evaluate live `SKL2` hierarchies, dual-quaternion motors (`pga_f64`), morph weights, and wire all remaining unwired `etalon-render::skeletal` modules (`exoskeletal_cuticle` WGSL pipeline compilation, `cosserat_rod`, `dca_multibody`, `vbd_soft_tissue`, and `mobility_risk_eval`) so zero skeletal capabilities remain half-wired.
     - Replace the global 128-joint `SkinningPaletteUniform` (`4,176 B`) cap with:
       - **WebGPU:** resizable `storage` buffer holding `>= 2,048` joint dual-quaternions/matrices (growing up to adapter `maxStorageBufferBindingSize`).
       - **WebGL2:** `RGBA32F` bone palette texture (`>= 2,048` joints, e.g., `256 × 32` texels) bound directly in `mesh_webgl2_fast.wgsl`.
     - Remove the silent CPU skinning fallback when joint count exceeds 128; fail loudly with an explicit diagnostic if an adapter truly cannot allocate the requested bone palette.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\qualiaDB; cargo test -p qualia-core-db --lib render::portal::slot_residency; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p qualia-core-db --lib render::portal::skinning; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Test asserts: adding/swapping slot B leaves slot A's generation ID and skeletal playback time unchanged; 2,048-joint palette packs/indexes cleanly without truncation; `Select-String -Path crates/qualia-core-db/src/render/portal/scene_loader.rs -Pattern 'cotter-bend-roads|recolor_monochrome_eucalyptus'` returns `0` matches.
- **Pitfalls & Re-plan Triggers:** Coordinate minimal edits to `portal/mod.rs` with `SOTA-01B` via coordinator so there are no merge conflicts.

---

### `SOTA-01D` — `qualia-geospatial` WASM Enablement & `webizen-render::geo_viewport` GPU Pipelines (Wave 1)

- **Closes IDs:** `REQ-EARTH-01`, `REQ-EARTH-02`, `REQ-EARTH-05` (library foundation).
- **Owning Repo & Disjoint Files (`qualiaDB`):**
  - `crates/qualia-geospatial/Cargo.toml` and `crates/qualia-geospatial/src/**` (feature-gate native-only I/O)
  - `crates/webizen-render/src/geo_viewport/` (directory-backed module `< 500` LOC/file)
- **Exact Engineering Changes:**
  1. **`crates/qualia-geospatial/Cargo.toml:13`:** Change `qualia-core-db = { workspace = true }` to `qualia-core-db = { workspace = true, default-features = false }`. Gate any filesystem/network modules under `#[cfg(feature = "native-io")]` so pure WGS84/GDA2020/AHD/OCS geodesy, tiling, and strata logic compile cleanly on `wasm32-unknown-unknown`.
  2. **`crates/webizen-render/src/geo_viewport/`:** Replace 1-line CPU-only re-exports with real Etalon GPU render pipelines and `prism`-validated WGSL shaders:
     - `cdlod_terrain.wgsl` + `cdlod_pipeline.rs`: GPU quadtree morphing terrain patches with crack-free vertical skirts fed by `.f32` heightfield textures and `f64 → f32` floating-origin relative transforms.
     - `vector_overlay.wgsl` + `vector_pipeline.rs`: curved Earth-surface PMTiles/MVT road, waterway, building-footprint, and contour vector rendering + SDF label atlas.
     - `atmosphere_limb.wgsl` + `limb_pipeline.rs`: Rayleigh/Mie/Ozone planetary horizon limb shader scaling seamlessly from orbital (`M0`) down to ground (`M2`).
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\qualiaDB; cargo check -p qualia-geospatial --target wasm32-unknown-unknown --no-default-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo check -p webizen-render --target wasm32-unknown-unknown; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p webizen-render --lib geo_viewport; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }` (including `prism` validation of all 3 new WGSL shaders and CDLOD morph/skirt continuity checks).
- **Pitfalls & Re-plan Triggers:** Check whether `qualia-geospatial` re-exports any crate in `qualiaDB` that still assumes `std`; gate only the offending submodule, never weakening core geodesy accuracy.

---

### `SOTA-02A` — `etalon-sim` `quad_bvh64` Wiring & Real Funnel NavMesh (Wave 1)

- **Closes IDs:** `REQ-SIM-01`, `REQ-RIG-03` (navmesh steering).
- **Owning Repo & Disjoint Files (`etalon`):**
  - `crates/etalon-sim/src/xpbd_solver.rs`
  - `crates/etalon-sim/src/character/physics_step.rs`
  - `crates/etalon-sim/src/quad_bvh64.rs` (public query helpers only if needed)
  - `crates/etalon-sim/src/navigation/navmesh.rs` (decompose to `navigation/navmesh/` if `> 500` LOC)
- **Exact Engineering Changes:**
  1. Wire existing 4-wide SAH BVH (`quad_bvh64.rs`) into `xpbd_solver.rs` and `character/physics_step.rs` for real broad-phase/narrow-phase capsule/sphere/OBB vs. static world triangle-mesh collision (terrain chunks, buildings, **multi-layer bridges and overhangs** — zero upward snapping to max-Y heightfield).
  2. Fix `navigation/navmesh.rs` (which currently lies in its docstring while returning raw polygon centroids over a fixed 128-poly manual array):
     - Implement the real **Simple Stupid Funnel Algorithm** (string-pulling across ordered portal edge pairs) producing shortest smooth waypoints around concave corners and bridge ramps.
     - Add a dynamic runtime `NavMeshBuilder` generating connected walkable polygons (with slope limit `<= 42°`, step-up clearance, and vertical multi-layer separation) from terrain + static `.10d` collider triangles, replacing the hardcoded 128-poly cap with caller-bounded arena/slice storage (`#![no_std]`-compatible).
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\etalon; cargo check -p etalon-sim --target wasm32-unknown-unknown --no-default-features; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p etalon-sim --lib; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Required new tests: (a) under-bridge walk stays beneath deck without snapping up, (b) L-shaped concave corridor path matches analytical funnel string-pull length (strictly shorter than centroid path), (c) `> 128` polygons build and pathfind cleanly, (d) `> 42°` slope blocks traversal.
- **Pitfalls & Re-plan Triggers:** Preserve `#![no_std]` compatibility of `etalon-sim` (use `alloc` behind feature flag only where dynamic builder requires it, keeping zero-heap hot-path queries).

---

### `SOTA-02B` — `hypermedia-production` Real GIS Codecs & Real DEM Watercourse (Wave 1)

- **Closes IDs:** `REQ-EARTH-02`, `REQ-EARTH-03`, `REQ-EARTH-05` (codec/builder foundation).
- **Owning Repo & Disjoint Files (`hypermedia-production`):**
  - `crates/locus-geospatial-codecs/src/pmtiles.rs`
  - `crates/locus-geospatial-codecs/src/mvt.rs`
  - `crates/locus-geospatial-codecs/src/lidar.rs`
  - `crates/terrain-erosion-solvers/src/cotter_watercourse.rs` (or owning crate path matching `catchment_strata.rs`)
  - `crates/terrain-erosion-solvers/src/catchment_strata.rs`
- **Exact Engineering Changes:**
  1. **`pmtiles.rs:181-216`:** Replace interleaved directory decoding with spec-compliant **PMTiles v3 columnar SoA** decoding (`num_entries`, delta-varint `tile_id` array, `run_lengths`, `lengths`, `offsets`, leaf-directory recursion, 127-byte header check). Add real gzip, brotli, and zstd decompression (`internal_compression` & `tile_compression`).
  2. **`mvt.rs`:** Implement a full spec-compliant Mapbox Vector Tile `.pbf` protobuf decoder (message tags, zigzag `MoveTo`/`LineTo`/`ClosePath` geometry commands, winding-order ring classification, property key/value dictionaries, layer extent scaling).
  3. **`lidar.rs`:** Add LAZ compressed point-cloud decoding and LAS 1.4 point record formats `6–10` (CRS WKT VLR parsing, classification bitflags, GPS time, RGB/NIR).
  4. **`cotter_watercourse.rs` & `catchment_strata.rs:39-165`:** Replace hardcoded `sin/cos/smoothstep` height/river formulas with real **GeoTIFF / ELVIS LiDAR DEM** ingestion feeding `terrain-erosion-solvers` priority-flood sink filling + D8/D∞ flow accumulation to extract channel-conforming thalweg splines, bank widths, bed depths, and flow-velocity vectors. Keep any synthetic test terrain strictly inside `#[cfg(test)]`.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\hypermedia-production; cargo test -p locus-geospatial-codecs; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `cargo test -p terrain-erosion-solvers; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Round-trip tests against **real** spec fixtures: a real PMTiles v3 gzip-compressed archive (127 B header), a real `.pbf` MVT tile, a real LAS 1.4 format-6 fixture, and a real GeoTIFF DEM crop (verifying non-zero elevation delta and zero `sin/cos` fixture fallback).
- **Pitfalls & Re-plan Triggers:** Pure-Rust decompression crates only (avoid C/C++ build-script deps that break `wasm32` or Windows CI). Verify `Cargo.lock` compatibility with `qualiaDB` pins before finalizing.

---

### `SOTA-02C-1` — `hypermedia-production` Real Geodesy, Earth & Urban Engines (`vol3_pillar13a` / `13b`) (Wave 1)

- **Closes IDs:** `ENF-01`, `ENF-10`, `REQ-GOV-04`, `REQ-EARTH-02`, `REQ-EARTH-03`, `REQ-ASSET-02` (real geospatial/open-world morphism engines).
- **Owning Repo & Disjoint Files (`hypermedia-production`):**
  - `crates/asset-production-vibe/src/vol3_pillar13a_openworld_geodesy_geospatial/**`
  - `crates/asset-production-vibe/src/vol3_pillar13b_cosmos_earth_urban/**`
- **Exact Engineering Changes:**
  1. Delete **every** `wb_heightfield_mesh(6, 6, 100.0, 8.0)` rubber-stamp, every 26-byte invalid PMTiles stub writer, and every fabricated `"verified": true` boolean (`stac_provenance_verified`, `sink_breach_enforced`, `hilbert_ordered`).
  2. Wire every existing real backend crate directly: `geodesy-spatial-analysis`, `locus-geospatial-codecs` (`SOTA-02B` PMTiles v3 SoA / MVT `.pbf` / LAZ & LAS 1.4), `terrain-erosion-solvers`, `terrain-brushes`, `biosphere-authoring-forge`, `svt_dag_cook`, and QualiaDB `qualia-geospatial` / `domains`.
  3. **Implement every missing real geodesy, open-world, ocean, meteorology, cosmos, or urban solver/geometry generator** in the owning crate so **100% of `13a` and `13b` morphisms execute genuine math and emit genuine geometry/data** — **zero `MorphismNotImplemented` escapes and zero proxy-mesh stubs.**
  4. Preserve `OPERATIONS.len() == ontology::MORPHISMS.len() == 1300`, `ONTOLOGY_NQUINS.len() == 3900`, and `CATEGORIES.len() == 84`.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\hypermedia-production; cargo test -p asset-production-vibe vol3_pillar13; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `Select-String -Path crates/asset-production-vibe/src/vol3_pillar13a_openworld_geodesy_geospatial,crates/asset-production-vibe/src/vol3_pillar13b_cosmos_earth_urban -Recurse -Pattern 'wb_heightfield_mesh\(6,\s*6|MorphismNotImplemented'` returns `0` matches.
  - Real round-trip functional tests exercise generated terrain, PMTiles headers (`127 B`), MVT geometries, and geodesic transforms on non-default inputs.

---

### `SOTA-02C-2` — `hypermedia-production` Real Imaging, 3D, Rig, VFX, Audio & CAD Engines (`vol2_pillars1..12`) (Wave 1)

- **Closes IDs:** `ENF-01`, `ENF-10`, `REQ-GOV-04`, `REQ-ASSET-02` (real authoring/media/rig/CAD morphism engines).
- **Owning Repo & Disjoint Files (`hypermedia-production`):**
  - `crates/asset-production-vibe/src/vol2_pillars1_to_4_imaging_3d_surface/**`
  - `crates/asset-production-vibe/src/vol2_pillars5_to_8_rig_game_vfx_nle/**`
  - `crates/asset-production-vibe/src/vol2_pillars9_to_12_audio_dtp_cad_hypermedia/**`
- **Exact Engineering Changes:**
  1. Delete every stub scalar formula, proxy-mesh shortcut, and fabricated `"verified": true` boolean across `vol2_pillars1_to_4`, `vol2_pillars5_to_8`, and `vol2_pillars9_to_12`.
  2. Wire every existing real crate directly: `radiance-camera-raw`, `radiance-color-grading`, `surface-pbr-studio`, `surface-layered-codecs`, `kinetics_skeletal_skl2`, `native_skin_bind`, `kinetics-garment-draping`, `kinetics-motion-compositor`, `acoustics-daw-session`, `manifold-bim-csg`, `drafting-geometry`, `layout-*`, `chronicle-*`, and `discourse-*`.
  3. **Implement every missing real imaging, 3D surface, rigging, VFX, NLE, audio, DTP, CAD, or hypermedia operator** in its owning crate so **100% of `vol2` morphisms execute genuine pipelines** — **zero `MorphismNotImplemented` escapes and zero proxy-mesh stubs.**
  4. Preserve `OPERATIONS.len() == ontology::MORPHISMS.len() == 1300`, `ONTOLOGY_NQUINS.len() == 3900`, and `CATEGORIES.len() == 84`.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\hypermedia-production; cargo test -p asset-production-vibe vol2_pillars; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `Select-String -Path crates/asset-production-vibe/src/vol2_pillars* -Recurse -Pattern 'wb_heightfield_mesh\(6,\s*6|MorphismNotImplemented'` returns `0` matches.
  - Real functional tests verify genuine buffer/mesh/audio/CAD outputs across each pillar group on non-default inputs.

---

### `SOTA-02C-3` — `hypermedia-production` Real Life-Science, Physics, Math & Fab Engines (`vol3_pillar14..16`) & Phase 3 HMC (Wave 1)

- **Closes IDs:** `ENF-01`, `ENF-10`, `REQ-GOV-04`, `REQ-ASSET-02` (real scientific/engineering morphism engines + genuine Phase 3 vertical slice).
- **Owning Repo & Disjoint Files (`hypermedia-production`):**
  - `crates/asset-production-vibe/src/vol3_pillar14_life_sciences/**`
  - `crates/asset-production-vibe/src/vol3_pillar15_physics_quantum_robotics/**`
  - `crates/asset-production-vibe/src/vol3_pillar16_math_logic_fab/**`
  - `crates/asset-production-vibe/src/hero_materials/compiler.rs` (lines 607–657)
- **Exact Engineering Changes:**
  1. **`hero_materials::compile_phase3_vertical_slice_hmc` (`crates/asset-production-vibe/src/hero_materials/compiler.rs:607-657`):** Delete `build_lookdev_swatch_mesh()` (4-vert 2-tri flat quad with `[0; 32]` zero textures) and emit genuine multi-material Eucalyptus `STEM-E` cohorts, vehicle clearcoat/glass, and water thermal meshes with real non-zero textures and valid `HOLO 0x0306` + `MAT1` digests.
  2. **`vol3_pillar14_life_sciences`, `vol3_pillar15_physics_quantum_robotics`, `vol3_pillar16_math_logic_fab`:** Delete all stub scalar/proxy-mesh shortcuts and fabricated `"verified": true` booleans. Wire every existing real crate (`biosphere-authoring-forge`, `kinetics-continuum-multiphysics`, `kinetics-block-simulation`, `electromagnetics-rf-sensing`, `locus-parametric-solver`, `provenance-stego-physical`, QualiaDB `domains`/`modalities`/`solvers`/`specialized_libs`/`qualia-sim`) **AND implement every missing real solver/simulation backend** so **100% of `vol3_pillar14..16` morphisms execute real engines** — **zero `MorphismNotImplemented` escapes and zero proxy-mesh stubs.**
  3. Preserve `OPERATIONS.len() == ontology::MORPHISMS.len() == 1300`, `ONTOLOGY_NQUINS.len() == 3900`, and `CATEGORIES.len() == 84`.
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\hypermedia-production; cargo test -p asset-production-vibe vol3_pillar14; cargo test -p asset-production-vibe vol3_pillar15; cargo test -p asset-production-vibe vol3_pillar16; cargo test -p asset-production-vibe hero_materials; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `Select-String -Path crates/asset-production-vibe/src/vol3_pillar14_life_sciences,crates/asset-production-vibe/src/vol3_pillar15_physics_quantum_robotics,crates/asset-production-vibe/src/vol3_pillar16_math_logic_fab -Recurse -Pattern 'wb_heightfield_mesh\(6,\s*6|MorphismNotImplemented'` returns `0` matches.
  - Assert `compile_phase3_vertical_slice_hmc` output contains `> 1,000` triangles, distinct multi-material bindings, and non-zero texture SHA-256 digests.
- **Pitfalls & Re-plan Triggers:** Never delete entries from `OPERATIONS` or `ontology::MORPHISMS` (catalog invariant is strictly `1300` / `3900` / `84`). Keep solver implementations `#![no_std]` / deterministic fixed-point where required by QualiaDB crate contracts.

---

### `SOTA-02D` — `synth` `auto-realism` High-Res Foliage Cards & ZIP Deflate Upgrader (Wave 1)

- **Closes IDs:** `REQ-ASSET-01`, `REQ-ASSET-02`, `REQ-RENDER-05`, `SHD-11`, `SHD-12` (authoring pipeline half).
- **Owning Repo & Disjoint Files (`synth`):**
  - `crates/synth-cli/src/commands/auto_realism/enrich.rs` (lines 146–152, 285–287) — confirm exact path via workspace search before editing
  - `crates/synth-cli/src/commands/upgrade_hmc.rs` (lines 272–279)
- **Exact Engineering Changes:**
  1. **`auto-realism` (`enrich.rs`):**
     - Raise baked PBR map resolutions from `64/128/256` to tier-appropriate resolutions: `512×512` (`H0–H2`), `1024×1024` (`H3`), `2048×2048` (`H4–H6`), emitting mipmapped KTX2 textures alongside PNG open masters.
     - Stop discarding the pixel buffer from `rasterize_falcate_sprig_alpha_rgba8` (`lines 285-287`): render at `>= 1024×1024` RGBA8 (with crisp alpha channel, leaf venation, normal map, and roughness/SSS maps), encode to KTX2, and **bind it directly onto `.10d` alpha-masked foliage cards** with `opacity_mode = Mask (1)`, `double_sided = true`, and `wind_enabled = 1` (activating `SHD-11` PROSPECT-D).
     - Enforce unit-factor material lock (`base_color = [1.0, 1.0, 1.0, 1.0]`, `roughness = 1.0`) whenever albedo/ORM textures carry authored values (`SHD-12`).
  2. **`upgrade_hmc.rs:272-279`:** Add Deflate (ZIP compression method `8`) extraction alongside Store (method `0`) with fail-closed CRC32 and declared uncompressed-size cap validation (preventing zip-bomb exhaustion).
- **Verification (PowerShell 5.1):**
  - `$env:CARGO_TARGET_DIR = 'c:\github\synth\target-0417'; Set-Location c:\github\synth; cargo test --bin synth auto_realism; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - `$env:CARGO_TARGET_DIR = 'c:\github\synth\target-0417'; cargo test --bin synth upgrade_hmc; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Assert output `.10d` of `auto-realism` has `>= 1024×1024` alpha-masked sprig texture (`A < 255` cutouts present, non-flat `std > 10`), `op=1, ds=true, wind=1`, unit factors, and that `upgrade_hmc` extracts a real Deflate-compressed legacy `.hmc` fixture and rejects a corrupted CRC.
- **Pitfalls & Re-plan Triggers:** Never touch `c:\github\synth\target` or `c:\github\synth\target-studio`. Verify the exact crate/file path of `enrich.rs` and `upgrade_hmc.rs` inside `synth` before editing.

---

### `SOTA-03` — `webizen-website` Incremental Streaming, Real Worker & Lean Progressive Boot (Wave 2)

- **Closes IDs:** `REQ-RENDER-01`, `REQ-RENDER-05`, `REQ-ASSET-03`, `RUNTIME-04`, `ENF-08` (worker), regressions `9e749ca`, `835afaa`, `c0dd9b0`.
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `native/world-host/Cargo.toml` (coordinator-owned!)
  - `native/world-host/src/runtime/boot/mod.rs` and `portal_init.rs`
  - `native/world-host/src/runtime/frame_loop.rs`
  - `native/world-host/src/runtime/stream/hooks.rs` and `textures/fetch.rs`
  - `site/world/asset-worker.js` (thin generated/bindgen Web Worker entry hosting WASM worker module)
  - `site/world/hud-style.vibe`, `site/world/hud-layout.vibe`, `vibe_theme.rs:88-96`, and `native/world-host/src/runtime/ui/vibe_hud.rs` (replace Tron `#02060d` void with sunlit daylight boot; keep static `.css` strictly for pre-WASM bootstrap)
  - Delete untracked 1.52 GiB `site/pkg/native-world/qualified/` dirs
- **Exact Engineering Changes:**
  1. **`native/world-host/Cargo.toml` (coordinator):**
     - Move `anvil-core` and `anvil-gpu` out of `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` into `[dependencies]`.
     - Add `anvil-wasm`, `etalon-sim`, `webizen-render`, `hmc-kit`, `qualia-p64-runtime`, `qualia-audio`, `qualia-qdnf`, and `qualia-geospatial` (all now WASM-ready after Wave 1).
     - Deduplicate `fips204 = "0.4"` against `qualiaDB`'s `ml-dsa = "0.1.3"` to cut duplicate crypto code from WASM.
  2. **Incremental `O(delta)` Residency:** Replace monolithic `load_body_organs_colored` calls with `SOTA-01C` `add_asset_slot` / `swap_asset_lod` / `remove_asset_slot` / `set_slot_instances`.
  3. **Real Web Worker Streaming (`RUNTIME-04`):** Replace main-thread `WorkerAssetPool` (`stream/hooks.rs:228-276`) with `etalon-wasm::WorkerSteward` running inside a real `WorkerGlobalScope` using `SharedArrayBufferRing` (under COOP/COEP) with `Transferable` fallback for Range fetch, SHA-256/Merkle verification, KTX2 transcoding, and `.10d`/`.q42` parsing. Emit `"Web Worker: active"` ONLY when confirmed inside `WorkerGlobalScope`.
  4. **Fix Boot Regressions:**
     - Delete `if w.frames == 2 { creation_loader::finish(false); }` (`frame_loop.rs:148`). Dismiss the loading curtain only after terrain Ring 0, core hero slots, and authored sky/lighting are resident and the first lit frame has painted.
     - Replace `sky_preset(0)` pitch-black boot (`sun_intensity = 0.0, ambient = 0.02`) and Tron `#02060d` cyan SVG grid (`portal_init.rs:61-65`, `vibe_theme.rs:88-96`, pre-WASM base canvas background) with calm sunlit daylight boot (`AtmospherePreset::DaylightClear` + evaluated `time-of-day.vibe` / `ui_theme()`).
     - Fix `portal.tick(canvas, 16.0)` ms-vs-seconds bug to pass real `dt_s` (clamped `<= 0.1 s`).
     - Fix `w.receipt["graphics_backend"]` vs `"renderer"` mismatch (`boot/mod.rs:344`) so `mark_first_frame(Some(actual_backend))` always records the live backend.
     - Parallelize initial boot fetches (`Promise::all`-equivalent futures); replace 14-URL 404 texture probing with exact `qhmc:OntologicalIndex` lookups (`0` expected 404s on boot).
     - Enforce `REQ-RENDER-05` fail-closed texture admission: reject `load_texture_encoded() == Ok(false)` or `Err(...)` for approved textured `.10d` assets instead of silently rendering flat untextured shells.
  5. **WASM Size & Bloat Hygiene:** Remove 74 untracked `site/pkg/native-world/qualified/` directories (`1.52 GiB`). Profile `webizen_world_bg.wasm` with `twiggy`, run `wasm-opt -Oz`, and verify Brotli transfer size `<= 4 MiB` (raw target `<= 10 MiB`; fail loudly if `> 25 MiB`).
- **Verification (PowerShell 5.1):**
  - `Set-Location c:\github\webizen-website\native\world-host; cargo check --target wasm32-unknown-unknown; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Build WASM (`wasm-pack` / `tooling/native-host/build.ps1`), run `wasm-opt -Oz`, measure raw + Brotli byte sizes, run `node tests/ewm-v2/verify_dual_backend.mjs` checking: `0` HTTP 404 texture probes, `worker_scope === "WorkerGlobalScope"`, curtain dismissed only after hero+terrain residency, daylight non-black first frame, and single-slot swap preserves unrelated skeletal playback time.
- **Pitfalls & Re-plan Triggers:** If raw WASM still exceeds `10 MiB` / Brotli `4 MiB` after removing `fips204`, attach `twiggy top -n 30` output and split optional heavy labs/editors into lazy secondary `.wasm` or `.qap` chunks rather than stripping rendering quality.

---

### `SOTA-04` — Real `Anvil` Tiering, GPU Culling, `qualia-audio`, Harding Readback & Honest Telemetry (Wave 2)

- **Closes IDs:** `SHD-07`, `SHD-08`, `REQ-RENDER-02`, `REQ-RENDER-03`, `REQ-SIM-04`, `REQ-UX-01`, `RUNTIME-02`, `RUNTIME-03`, `RUNTIME-05`, `ENF-08`.
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `native/world-host/src/runtime/anvil_output_guard/wasm_portal_bridge.rs` (retire duplicated heuristics in favor of `anvil-core` + `anvil-wasm`)
  - `native/world-host/src/runtime/instances/portal_fast.rs`
  - `native/world-host/src/runtime/stream/species_lod.rs` (budgeting half only)
  - `native/world-host/src/runtime/audio/` (new `qualia-audio` `AudioWorklet` bridge `< 400` LOC)
  - `native/world-host/src/runtime/play/state.rs:164` and `world_grid/gpu_types.rs:12` (remove dead WGSL strings)
  - `native/world-host/src/runtime/boot/portal_init.rs:189-214` (honest `ShaderBound` telemetry)
- **Exact Engineering Changes:**
  1. **Real `Anvil` Hardware Tiering (`SHD-07`, `5431d2d`/`9e749ca` fixes):**
     - Remove the hardcoded `runtime_tier_u8 = 1` clamp on automatic browser boots (`wasm_portal_bridge.rs:109-124`) so `H4` discrete & `H5` workstation GPUs auto-select Tier A.
     - Feed `anvil-core::AnvilHwProfile` (`H0`–`H6`) + `anvil-wasm` adapter probe directly into `PortalGpu::apply_anvil_profile`.
     - Enable directional shadows (`>= 1024² × 2` Vogel PCF) on `H1WebGpuCompat`, `H2MobileTile`, `H3DesktopIntegrated`, and WebGL2, and preserve `enable_temporal_cie_xyz` / MSAA appropriately.
  2. **GPU Culling & Prototype-Scoped Budgeting (`REQ-RENDER-03`):**
     - Wire `SlabIndirectCullGpu` and fix `SPC-04` (charge unique prototype mesh triangles once + compact instance struct cost, never `proto_tris * instance_count`).
     - Raise/fix `per_species_soft_cap` (eliminating the 3-tree eucalyptus cap) and tune `runtime_cull_radius_m` (`instances/portal_fast.rs:17-49`) so canopies and shrubs populate naturally across the catchment.
     - Delete all subterranean `(0, -500, 0)` culling sentinels — emit zero-count indirect draw groups instead.
  3. **Wire All SOTA Passes (`SHD-08`):** Wire `biome_grass.wgsl`, `IblCubemapGenerator`, `volumetric_fog`, `AtmospherePreset` (default non-zero aerial haze), `HolographicPipelineGpu`, and GPU `R32Uint` semantic RDF picking.
  4. **Real `OUT-05` Harding Flash Guard (`REQ-UX-01`, `RUNTIME-05`):** Downsample actual rendered GPU framebuffer luminance to `16×16` (global + 2×2 quadrants) via non-blocking `map_async` ring buffer; enforce ITU-R BT.1702 `< 3.0 Hz` (duty-of-care `<= 2.95 Hz`) on both luminance and saturated-red transitions across all tiers `H0`–`H6`. Delete the analytical sky-color constant fake.
  5. **Opt-In `qualia-audio` (`REQ-SIM-04`):** Mount a muted-by-default WebAudio `AudioWorklet` driven by `qualia-audio` (`SpatialListener::from_pga_motor_blades`, `FlutterQacSynthesizer` coupled to live wind flutter, and spatial `.qac` water/fauna cues). Verify muted mode preserves 100% of tasks.
  6. **Honest Telemetry (`RUNTIME-02`, `RUNTIME-03`, `ENF-08`):** Delete dead `PLENUM_HOLO_RAYMARCH_WGSL` and `etalon_tile_emf_v1_1.wgsl` string constants. Emit `EventKind::ShaderBound` and HUD shader readouts strictly by querying actually compiled pipeline handles in `PortalGpu`.
- **Verification (PowerShell 5.1):**
  - Run `tests/ewm-v2/verify_dual_backend.mjs` across WebGPU (H4/H5 + simulated H3 iGPU) and WebGL2: assert shadows visible in both backends, `0` `(0,-500,0)` sentinel instances, `> 3` eucalyptus trees rendered in TierC profile, real `16×16` readback triggers Harding damper under an injected `6 Hz` test strobe, and `ShaderBound` telemetry lists ONLY actually compiled WebGL2 shaders when forced to WebGL2.
  - Note: WebGPU/WebGL2 `verify_dual_backend.mjs` also validates `SOTA-01A`/`SOTA-01B` end-to-end live pixels.
- **Pitfalls & Re-plan Triggers:** Check `HardingFlashGuard` async readback cost on mobile `H2` (keep `16×16` downsample strictly single-pass blit + `1024 B` staging ring).

---

### `SOTA-05` — Recovery, Controls, Visitor Chrome & Live `.vibe`/`.q42.yaml` Execution (Wave 2)

- **Closes IDs:** `REQ-CORE-05`, `REQ-CORE-07`, `REQ-RENDER-04` (`device.lost`), `REQ-UX-02`, `REQ-UX-03`, `REQ-UX-04`, `RUNTIME-06`, `RUNTIME-07`, `RUNTIME-11` (`q42_admit`), `ENF-13`, regressions `139c091`, `016cfad`.
- **Owning Repo & Disjoint Files (`qualiaDB` + `webizen-website`):**
  - `qualiaDB/crates/vibescript-abi/src/ui_vec_sdk.rs` & `crates/vibe/src/stdlib_v2/ui_vec_surface/` + `web_runtime/layout_virtual.rs` (`ui.tokens`, `ui.media`, `ui.rule`, `ui.stylesheet`, `ui.avoid_overlap`, upgraded `ui.solve` / `layout.solve_flex`)
  - `native/world-host/src/runtime/recovery.rs`
  - `native/world-host/src/runtime/cartridge_mount.rs`
  - `native/world-host/src/runtime/play/keyboard_dispatch.rs` and `input/{keyboard.rs, pointer.rs}`
  - `native/world-host/src/runtime/ui/` (`vibe_hud.rs`, `hud_styles.rs`, `help_hud.rs`, clean-view, `?diag=1` gating, mobile bars), `history_dossier/navigator.rs`, `rdf_diagnostics/hud.rs`, `site/world/hud-style.vibe`, `site/world/hud-layout.vibe` (removing Rust `const CSS` blobs and `@media` layout overrides from `site/index.html` and `site/world/native.css`)
  - `native/world-host/src/runtime/australia_map/tile_fetcher.rs` (lines 112–135)
  - `native/world-host/src/runtime/proximity_scheduler/policy.rs` (`line 218`)
  - `native/world-host/src/runtime/instruments/story_studio_hud.rs` (`line 34`)
  - `native/world-host/src/runtime/q42_admit.rs` (`line 14`)
  - `site/world/ambient-encounters.vibe`, `site/world/time-of-day.vibe`, `data/ewm/cartridges/cotter-realism-rig.vibe`, `data/ewm/ontologies/environment-resolver.vibe`
- **Exact Engineering Changes:**
  1. **`recovery.rs:138-143` (`device.lost` Auto-Recovery):** Collect needed asset/texture descriptors while borrowing, **drop the `RefCell` mutable borrow before `textures::hydrate(...).await`**, then re-acquire and re-upload all resident EWM `add_asset_slot` entries (not only `w.resident_js_assets`, which is `None` in default EWM mode!). Keep `requestAnimationFrame` alive continuously.
  2. **`cartridge_mount.rs:63-88`:** Append dropped cartridges into active world slots (non-destructive) and actually parse/mount `.n3`, `.emf`, `.m64`, and `.qac` drops (no silent no-ops).
  3. **Fix Broken Controls (`139c091`):**
     - Remove `"wave"` hijack of `Q` in `FlyGlide` (`play/keyboard_dispatch.rs:78-87`) so `Q`/`E` descend/ascend cleanly in flight (bind Wave to a non-conflicting emote key or HUD action).
     - Deduplicate `E` (Inspect), `M`, and `F` listeners across `keyboard_dispatch.rs:88-112` and `input/keyboard.rs:146-160`.
     - Align `pointer.rs:132-133` with `help_hud.rs:79`: **Right-Drag = Smooth Mouse Look**; Middle-Drag or Shift+Right-Drag = Pan. Update `U` vs `H` docs/tooltips to match reality.
  4. **VibeScript-for-CSS Visitor Chrome & Accessibility (`REQ-CORE-07`, `ENF-13`, `REQ-UX-02`, `REQ-UX-03`, `REQ-UX-04`):**
     - Author `site/world/hud-style.vibe` (`ui.media`, `ui.tokens`, `ui.rule`, `ui.stylesheet`) and `site/world/hud-layout.vibe` (`layout.solve_flex`, `ui.solve`, `ui.anchor_position`, `ui.avoid_overlap`, `ui.patch_batch`), evaluated natively via `PoetSnapshot` in `runtime/ui/vibe_hud.rs`.
     - Remove hardcoded `const CSS` `<style>` blobs from `hud_styles.rs`, `history_dossier/navigator.rs`, and `rdf_diagnostics/hud.rs`, inline `<style id="webizen-v034r7-responsive">` from `site/index.html`, and `@media` `!important` HUD layout hacks from `site/world/native.css`.
     - Consolidate the 8 floating chrome strips into calm, `en-AU` default UI (`0 px²` HUD overlap verified on desktop `1440×900`, tablet, portrait mobile `390×844`, and landscape mobile `844×390` using `ui.media` + `100dvh` and `data-active-input="mouse|touch|keyboard"`).
     - Gate `#native-asset-pill` and raw developer telemetry strictly behind `?diag=1`.
     - Restore **Sound** and **Clean View** buttons on mobile via `hud-layout.vibe` + `hud-style.vibe`.
     - Add `#native-minimap`, `#native-atlas-drawer`, `#native-anatomy-drawer`, and `#native-dash-phone` to `html.clean-view` hide rules; fix `?lab=1` `#native-proof-lab` overlap over `#native-explore-dock`.
     - Ensure full non-spatial, keyboard-operable, screen-reader-accessible equivalent panels over the exact same `.q42` state, honor `prefers-reduced-motion`, and preserve `authority_from_purpose: false` (`rights_filter.rs`). All new UI added in Waves 3–5A (`SOTA-07..14A`) MUST also be styled and laid out in `.vibe`.
  5. **`australia_map` Offline Fallback & Leak Fix (`tile_fetcher.rs:112-135`):** Store `Closure` handles inside the tile entry struct and drop them cleanly on LRU eviction (eliminating 2 `Closure::forget()` leaks per tile). Provide an embedded low-res offline Australian coastline/graticule vector fallback when `/tiles/{style}/{z}/{tx}/{ty}.png` is unreachable (zero silent 404 console spam).
  6. **Live `.vibe` & `.q42.yaml` Execution (`RUNTIME-06`, `RUNTIME-07`):**
     - Load and evaluate `time-of-day.vibe`, `cotter-realism-rig.vibe`, `environment-resolver.vibe` (with real verified SHA-256, deleting `vibe_sha256: ""`), and `input_camera` via persistent `PoetSnapshot` (zero `strip_prefix("let ")` scraping in `proximity_scheduler/policy.rs:218` — add real `fn policy(...)` to `ambient-encounters.vibe`).
     - Read all 12 `realism_rig` fields plus `q42_volumes`, `vibe_scripts`, and `hmc_bundles` from `cotter-field-study.cartridge.q42.yaml` (eliminating silent shadowing). Verify `loader-art.q42.yaml` SHA-256/SVG digests.
     - Delete `const SANDBOX_PREVIEW_SEED: [u8; 32] = [0x5A; 32];` from `instruments/story_studio_hud.rs:34` (signing uses real ephemeral/user key custody or explicit unsigned-preview flag).
     - Enforce fail-closed `qecp_signature` + served `.wasm` SHA-256 verification inside `q42_admit.rs:14`.
- **Verification (PowerShell 5.1):**
  - Fault-injection Playwright test: trigger `WEBGL_lose_context` / WebGPU `device.destroy()` while firing pointer events -> assert zero `RefCell` panic AND non-empty canvas pixels identical in object count after recovery.
  - Automated Playwright tests verifying: `0 px²` HUD overlap across 4 viewports, `window.__webizenVibeHudLayout.engine === "vibescript-0.2"` + `<style id="webizen-vibe-stylesheet">`, `0` legacy `#native-v034-hud-layout`/`#webizen-v034r7-responsive` tags, `Q` descends in `FlyGlide`, `E` fires exactly once per keypress, Right-Drag rotates camera yaw/pitch, Sound & Clean View clickable on mobile, `100` map tile fetches + evictions keep JS heap flat, and changing a `.vibe` value updates live scene behavior without recompiling Rust.
  - **Gate `HG-1`:** Stop and present live WebGPU + WebGL2 + mobile screenshots for Timothy's review before moving to Wave 3 (or continue Wave 3 if pre-authorized).
- **Pitfalls & Re-plan Triggers:** Check `ambient-encounters.vibe` and `site/realms/*.vibe` for any `ui_theme` omissions (4 of 7 realms currently lack `ui_theme`) and add explicit defaults rather than silent Rust fallbacks.

---

### `SOTA-06` — Single Earth Datum & True `f64 → f32` Floating-Origin Spine (Wave 3)

- **Closes IDs:** `REQ-EARTH-01`, `REQ-EARTH-02` (engine purity), `RUNTIME-09`.
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `native/world-host/src/runtime/ocs_frames/origin.rs` (lines 370–431)
  - `native/world-host/src/runtime/plenum_world/floating_origin.rs` (lines 8–115)
  - `native/world-host/src/runtime/terrain/` (purge `REF_TERRAIN_MM`, `catchment_height_at`, camp bounding box)
  - `data/ewm/cartridges/cotter-*.q42.yaml` and `site/realms/*.vibe` (unify 4 contradictory Cotter datums)
- **Exact Engineering Changes:**
  1. Reconcile all 4 contradictory Cotter coordinate datums (eliminating the `11.5 km` horizontal / `96 m` vertical drift) to **one** surveyed `GDA2020 (EPSG:7844) / WGS84 / AHD (EPSG:5711)` anchor referenced via a single shared `.q42` datum resource.
  2. Wire `qualia-core-db::domains::geospatial::geodetic` + WASM-enabled `qualia-geospatial` (`SOTA-01D`) + Karney WGS84 ellipsoidal geodesic math under **OCS v2.2.0** (`Local ENU` ↔ `ECEF/WGS84` ↔ `Heliocentric ICRF` ↔ `Galactic`).
  3. Unify native/WASM `ScaleRegime` and implement **real** floating-origin rebasing in `recenter_quantized_if_needed` (`RUNTIME-09`): when camera distance from local anchor exceeds threshold (e.g., `512 m`), update the `f64` ECEF/ENU origin AND subtract the exact rebase delta from camera, active terrain tiles, vehicles, actors, and all resident `set_slot_instances` matrices in the same frame so GPU `f32` vertex positions stay near `(0,0,0)` (`< 1 mm` precision error over `> 50 km` travel).
  4. Purge `REF_TERRAIN_MM`, `catchment_height_at`, hardcoded camp rectangle, `CG_LEGACY_ORIGIN`, `CAR_BAKED_ORIGIN`, and `+0.06 m` lift workarounds from generic engine code (car/camper local origin fix finishes in `SOTA-11`).
- **Verification (PowerShell 5.1):**
  - Host `cargo test` (pure Rust, `> 0` tests): verify `0.0 m` drift across all Cotter manifest references; translate camera `50 km` east and `100 km` north through multiple rebases -> assert round-trip `f64` world-pose error `< 0.001 m` and `f32` render-relative offset stays bounded (`<= 512 m`).
  - `Select-String -Path native/world-host/src/runtime/** -Pattern 'REF_TERRAIN_MM|catchment_height_at|CG_LEGACY_ORIGIN'` returns `0` matches.
- **Pitfalls & Re-plan Triggers:** Keep a temporary compatibility shim only if `passat-b7` still has baked world coords before `SOTA-11` re-exports it — mark it strictly inside the asset manifest as an explicit `origin_offset_m` field, never hardcoded in Rust.

---

### `SOTA-07` — Real Multi-Scale GPU CDLOD Terrain, 8-Tile Cotter DEM & Multi-Region GIS (Wave 3)

- **Closes IDs:** `REQ-EARTH-02`, `REQ-EARTH-03`, `REQ-EARTH-04` (Stratum 0/3), `RUNTIME-08`, `RUNTIME-11`, `ENF-09`.
- **Owning Repo & Disjoint Files (`webizen-website` & `data-pack-builder`):**
  - `native/world-host/src/runtime/world_grid/` (wire `webizen-render::geo_viewport` GPU CDLOD + PMTiles/MVT + sky limb)
  - `native/world-host/src/runtime/stream/species_lod.rs:25-30` (activate `cotter-bend-roads.10d`)
  - `native/world-host/src/runtime/australia_map/inspector_dom.rs:144-169` and `play/world_events.rs:335-375`
  - `native/world-host/src/runtime/gis_ingest.rs` (wire real `locus-geospatial-codecs` from `SOTA-02B`)
  - `data-pack-builder/` (remove `C:/github/...` paths & Canberra z13 hardcode; compile real Overpass/ACT LiDAR/SLGA/PMTiles v3 packs)
  - `site/data/` / R2 packs (replace 7 stub `43–55 KB` regional biome terrains, empty 98 B `actmapi_cotter_buildings.geojson`, and 3-node `river-osm-overpass.json`)
- **Exact Engineering Changes:**
  1. Wire `SOTA-01D`'s `webizen-render::geo_viewport` GPU CDLOD quadtree, curved PMTiles/MVT vector layers, and planetary sky limb into `world-host`, retiring dead `DriveRegion`, CPU-only clipmap Rings 1–4, and grey `0.52` Ring-0 blocks.
  2. Activate all **8 real `1 km × 1 km` Cotter `.f32` DEM tiles** (verifying `< 0.05 m` edge seam delta) and remove `#[allow(dead_code)]` on `cotter-bend-roads.10d`. Re-ground all 1,483 placements on the actual rendered DEM (`<= 2 cm` gap).
  3. Fix `data-pack-builder` portability: replace hardcoded `C:/github/` paths with CLI/env config and generalize beyond Canberra z13 to compile **any** `(lat, lon, bbox)` into valid PMTiles v3 (127 B header, columnar SoA, compressed), MVT `.pbf`, real Overpass OSM roads/waterways/buildings (replacing empty 98 B buildings GeoJSON & 3-node river line), ACT LiDAR / ELVIS GeoTIFF DEMs, LandXML contours, and 6-horizon SLGA soil stratigraphy cutaways.
  4. Replace all **7 `43–55 KB` stub regional Australian biome terrains** with real DEM + KTX2 terrain packs (`< 4 MiB` per 1 km tile).
  5. Wire `gis_ingest.rs` to `locus-geospatial-codecs` (`SOTA-02B`) behind default-deny `NetworkDisclosureRegistry` (`0` external requests on boot until explicit user consent showing attribution, licence, and host).
  6. Fix `inspector_dom.rs:144-169` and `world_events.rs:335-375`: route all 150 `plenum-world-index` zones to genuine WGS84 coordinates and stream their real regional DEM/PMTiles realm (eliminating Talbingo→Cotter `(18.5, 22.0)` teleport and `"earth-solar-orbit"` dump; retiring `NAV-02`).
- **Verification (PowerShell 5.1):**
  - Run `data-pack-builder` for Cotter + 3 distinct Australian regions (Talbingo, Omeo 1834, Sydney, and/or Nullarbor) with zero `C:/github/` path usage.
  - Playwright multi-place test (`ENF-09`): assert clicking 4 distinct WGS84 pins loads 4 distinct DEM elevation profiles and distinct tile SHA-256 hashes, `0` external network requests pre-consent, `< 0.05 m` adjacent tile seam error, and `<= 2 cm` ground placement error.
- **Track Split Note:** Engine GPU CDLOD wiring, activation of the 8 in-repo Cotter `.f32` tiles + `cotter-bend-roads.10d`, portable `data-pack-builder`, `gis_ingest.rs`, `inspector_dom.rs`/`world_events.rs` routing, and self-contained regional DEM test packs run in **Track A (Overnight Cloud)**. Any large local-only external ELVIS LiDAR/SLGA pack uploads exceeding repo limits finish in **Track B (Morning Local)**. All new consent/inspector/GIS UI added in Waves 3–5A (`SOTA-07`–`SOTA-14A`) MUST be styled and laid out in VibeScript `.vibe` (`REQ-CORE-07`, `ENF-13`), zero Rust `const CSS` blobs or `@media` hacks.
- **Pitfalls & Re-plan Triggers:** Check external GIS rate limits/CORS before fetching; cache downloaded open-data sources locally with explicit attribution/licence manifests (`source-asset-licensing.n3`) so builds remain reproducible offline.

---

### `SOTA-08` — Real Hydrology, Multi-Layer Terrain Splats & Ephemeris Sky (Wave 3)

- **Closes IDs:** `REQ-EARTH-04` (Stratum 1/2), `REQ-EARTH-05`, `SHD-01`, `SHD-02`, `SHD-03`, `SHD-11`.
- **Owning Repo & Disjoint Files (`webizen-website` + generated terrain/water packs):**
  - `native/world-host/src/runtime/terrain/splat_materials.rs`
  - `native/world-host/src/runtime/play/tour_atmosphere.rs` (lines 285–350, replace 4-preset enum with `time-of-day.vibe` + astronomical ephemeris)
  - `native/world-host/src/runtime/water/` (wire real DEM-conformed watercourse + `.emf` water permittivity)
- **Exact Engineering Changes:**
  1. Generate & stream the real DEM-conformed Cotter watercourse via `SOTA-02B` (`synth build-cotter-watercourse` + `terrain-erosion-solvers` priority-flood/D8) with bathymetry depth, shoreline blending, flow velocity vectors, real refraction (`SOTA-01B`), and `.emf` water permittivity.
  2. Bind `terrain.wgsl` 8-layer triplanar / slope / elevation / moisture splats + `synth hero-materials` + `cook-dag` KTX2 SVT pyramids (eliminating `0.59 m/texel` blur and 53 m Play-Doh hills).
  3. Activate PROSPECT-D + SGGX velvet canopies (`is_foliage = true`) + `scatter_biome_instances` groundcover/understorey using real terrain slope/moisture masks.
  4. Wire `biosphere-authoring-forge` 6-band Rayleigh/Mie/Ozone sky with true astronomical solar/lunar ephemeris computed from `(lat, lon, utc)`, dynamic clouds/weather, and live evaluated `time-of-day.vibe` (replacing the 4 hardcoded presets in `tour_atmosphere.rs:285-350`).
  5. Wire unified bitemporal clock (`valid_time_tai_s`, `tx_time_s`, `branch_q`) across Stratum 0 (geology), Stratum 1 (fluvial/climate), Stratum 2 (continuous biosphere ontogeny), and Stratum 3 (reversible `Mode 0x03` earthworks).
- **Verification (PowerShell 5.1):**
  - Dual-backend Playwright captures at Dawn, Midday, Golden Hour, and Night across Cotter Bend + 1 regional biome: verify visibly warm golden-hour vs. neutral midday solar chromaticity, real water refraction/bed depth (non-opaque polygon), aerial haze on distant ridges, and `0.5 m` ground texture crispness near camera.
  - **Gate `HG-2`:** Stop and present live multi-place WGS84 terrain, river, and ephemeris sky captures for Timothy's review.
- **Pitfalls & Re-plan Triggers:** Keep solar/lunar ephemeris deterministic via `UTC` timestamp parameter so automated screenshot comparisons are reproducible without wall-clock flakiness.

---

### `SOTA-09` — 64 Hz `etalon-sim` Physics, Articulated Vehicles, Dismount & `CameraDirector` (Wave 4)

- **Closes IDs:** `REQ-SIM-01`, `REQ-SIM-02`, `REQ-SIM-03`, `REQ-RENDER-04` (`Hor+` FOV, Reverse-Z), `REQ-RIG-02` (vehicle hierarchies), `SKIRT-02`/`SKIRT-03` (real Rust replacements).
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `native/world-host/src/runtime/play/physics/` (new `< 450` LOC/file module wiring `etalon-sim`)
  - `native/world-host/src/runtime/play/vehicles/` (all 5 `vehicle-descriptor/v1` rigs + towing + thermal + dismount anywhere)
  - `native/world-host/src/runtime/play/camera_director.rs` (single-owner 6-DOF `CameraDirector`, replacing split paths in `camera_ctrl.rs:308-355`)
  - `site/world/drive-simulation.vibe` (evaluated hill-climb thermal & torque curve)
- **Exact Engineering Changes:**
  1. **64 Hz Fixed-Timestep Physics (`REQ-SIM-01`):** Wire `etalon-sim` (`SOTA-02A`): `CharacterController` + `xpbd_solver` + `quad_bvh64` static colliders built from real `.10d` bounds + `ZeroHeapNavMesh` (with real funnel string-pulling). Replace 2D English-substring cylinder obstacles and zero-velocity teleport-slide. Verify tangential wall sliding, `> 42°` cliff blocking, walking under bridges/overhangs without snapping upward, persistent step-up without 60 Hz bounce, and water wading/buoyancy.
  2. **Articulated Vehicles & Dismount Anywhere (`REQ-SIM-02`):** Wire `etalon-sim::LandVehicle6Dof` across all 5 `vehicle-descriptor/v1` rig classes (`solo-car`, `campervan`, `car-camper-trailer`, `4wd-caravan`, `4wd-rooftop-tent`):
     - Drive hierarchical wheel child transforms (`spin_rad`, `steer_rad`, suspension travel) every frame.
     - Articulated trailer hitch kinematics + jackknife angle guard + hitch/unhitch (`H`) + Deploy/Pack Camp (`K`).
     - Live hill-climb engine/coolant thermal load (`drive-simulation.vibe`), rear-mirror occlusion, wildlife yield, gentle deflection.
     - **"Dismount Anywhere" (`E`/`F`)** persisting parked vehicle at its exact 3D pose on terrain/roads.
     - Replace `MOCK-01` Python `TaxiSession` with real Rust integration tests driving compiled `SpaceTaxiSession`.
  3. **Unified Single-Owner `CameraDirector` (`REQ-SIM-03`, `REQ-RENDER-04`):**
     - One authoritative evaluation per frame with real `dt_s` and correct `fov_deg` (`Hor+` preserving `>= 52°` horizontal FOV on portrait phones), Reverse-Z `Depth32Float` infinite far plane (`0.05 m` leaf to `384,400 km` Moon).
     - `350–650 ms` `SE(3)` SLERP mode transitions, `[-π, +π]` shortest-arc yaw wrap, yaw-aligned non-ratcheting orbit pan (`0.25 m` to `400,000 km`).
     - True `0 m` eye-pivot 1st-person (`1.65 m` stand, `1.05 m` crouch, `0.85 m` sit, `±88°` pitch), zero-lag chassis-parented `CockpitDriver`/`BonnetHood` (`0.0 m` lag @ `100 km/h`, `±115°` head-look), over-the-shoulder 3rd-person, bounding-sphere specimen framing.
     - 5-ray 3D damped spring-arm occlusion pulling distance in without whipping pitch. Click-to-lock pointer + smooth touch gesture controls.
- **Verification (PowerShell 5.1):**
  - Host `cargo test` (`> 0` tests): tangential slide, `> 42°` block, under-bridge walk, hitch/unhitch proximity, jackknife guard, dismount pose persistence, shortest-arc yaw wrap, and Reverse-Z far-range precision.
  - Playwright live pixel-diff driving test: accelerate + steer + reverse + dismount + camera mode cycle -> assert pixel diff confirms wheels spin/steer, trailer articulates, vehicle stays where dismounted, and cockpit lag is `0 px` at speed.
- **Pitfalls & Re-plan Triggers:** Keep fixed-timestep accumulator clamped (max 4 substeps/frame) so tab switches never cause spiral-of-death physics stalls.

---

### `SOTA-10` — Live `SKL2` GPU Skinning, 13/13 IK, 60 Hz Ethology & Real Anatomy/X-Ray (Wave 4)

- **Closes IDs:** `REQ-RIG-01`, `REQ-RIG-02`, `REQ-RIG-03`, `RUNTIME-10`.
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - `native/world-host/src/runtime/rigging/` (Explorer 13/13 IK binding, vehicle-exit joint reset, `SKL2` GPU palette hookup)
  - `native/world-host/src/runtime/ethology/` (new `< 400` LOC module wiring `qualia-p64-runtime::EthologyMobScheduler`)
  - `native/world-host/src/runtime/instruments/species.rs` (lines 1243–1320, 2945–3052: replace fake algebraic Rhizosphere X-Ray)
- **Exact Engineering Changes:**
  1. **Live `SKL2` GPU Skinning (`REQ-RIG-01`):** Wire `SOTA-01C`'s `>= 2,048`-joint GPU bone palette on both WebGPU (storage buffer) and WebGL2 (`RGBA32F` texture). Delete the 11.8 FPS CPU skinning fallback path.
  2. **13/13 Explorer IK (`REQ-RIG-02`):** Bind all 13/13 Explorer IK joints including `pelvis_root` hip drop on slopes and left/right foot+toe ground contact raycasts against `quad_bvh64`. On vehicle exit, **reset every overridden joint (including `head`)** to clean rest pose before blending locomotion.
  3. **60 Hz Living Ethology (`REQ-RIG-03`):** Replace frozen parametric ellipse paths with `qualia-p64-runtime::EthologyMobScheduler` (`InstanceState64`, `ActiveCue64`, navmesh steering via `SOTA-02A`, consuming real `macropus_ethology` & `monaro_flora` `.p64`/`.n3` cartridges) plus active GPU cohort wind sway driven by `wind_field.rs` (`SOTA-01B`).
  4. **Real Rhizosphere X-Ray & Peelable Anatomy (`RUNTIME-10`):** Delete the algebraic `vigor`/`age` fake `.emf` telemetry generator in `instruments/species.rs`. Toggle real soil translucency pass, dynamically stream `rhizosphere.10d` + `.m64`/`.emf` subsurface buffers, and expose 5-scale peelable `PO:`/`UBERON:`/`FMA:` anatomy layers (closed cavity SDF containment, intrinsic radial depth `d ∈ [0,1]`, 3-stage `ShEx → N3Logic → SHACL`, 4-regime pathology).
- **Verification (PowerShell 5.1):**
  - Stress benchmark (Playwright WebGPU + WebGL2): spawn `>= 50` animated `SKL2` actors (`>= 1,000`–`2,048` active joints) -> measure `>= 55–60 FPS` steady state on desktop GPU (zero CPU skinning fallback) and verify frame-to-frame pixel diffs on moving kangaroo/explorer limbs.
  - Assert Explorer `head` resets cleanly after vehicle exit; assert Rhizosphere X-Ray fails visibly (not fabricated JSON) if `rhizosphere.10d` is absent and renders genuine root geometry when present.
  - **Gate `HG-3`:** Stop and present live driving, dismount, `SKL2` crowd, ethology, and X-Ray captures for Timothy's review.
- **Pitfalls & Re-plan Triggers:** Keep `EthologyMobScheduler` strictly on the rational 60 Hz tick (`60` ticks == `1_000_000 us`) decoupled from variable render framerate.

---

### `SOTA-11` — Flagship Hero Asset Realism Overhaul (Wave 5B — Track B: Morning Local)

- **Closes IDs:** `REQ-ASSET-01`, `REQ-RENDER-05`, `SHD-11`, `SHD-12`, all 16 rows of Section 5.2 measured binary audit.
- **Owning Repos (Local Workstation Only):** `eco-intent` (flora/fauna/humanoid), `poiesis` (vehicles/grounds/civic structures), executed via Track A's upgraded `synth` (`auto-realism`, `hero-materials`, `convert-3d`, `h6-master-export`).
- **Exact Engineering Changes (Masters First, Explicit Film/Game/Cartoon Derivatives):**
  Every flagship asset below must ship: multi-material separation + unit factor lock (`base_color=[1,1,1,1]`, `roughness=1.0`), `1024²–2048²` KTX2 mipmapped albedo/normal (`FRM1(3)`)/baked cavity AO/roughness/metallic maps (`std > 10`, zero flat 256² noise), `min_y = 0.0` local pivot, and complete `model-completion-claims` dossier recording open IDs and human acceptance status:
  1. **5 Hero Flora** (`eucalyptus-blakelyi`, `eucalyptus-camaldulensis`, `casuarina-cunninghamiana`, `acacia-dealbata`, `bursaria-spinosa`): split trunk/bark/branch/leaf materials; bind `SOTA-02D` high-res alpha-masked leaf/frond/blossom cards (`op=1, ds=true, wind=1` — activating `SHD-11` PROSPECT-D); fix buried `-5.412 m` / `-1.350 m` origins to `min_y = 0.0`; eliminate black X-root artifacts.
  2. **Fauna:** strip baked flat brown oval display plinth from `macropus-giganteus`, add `SKL2` rig + fur/PBR maps. Fix `neural-10d-v2` `anas-superciliosa`: rescale from `1.99 m` to realistic `0.55 m`, set `min_y = 0.0`, recompute `FRM1(3)` normals, bind 2048² PBR maps, add `SKL2`.
  3. **Humanoids:** UV-unwrap `explorer-male`, `explorer-female`, and `homo-sapiens-lod0`, bind `2048²` skin/fabric/SSS maps, upgrade to `SKL2` (zero flat-vertex-color PS1 mannequins).
  4. **Vehicles:**
     - Re-model multi-material `passat-b7` centered at local origin `[0,0,0]` (`min_y = 0.0`), proper UVs, clearcoat paint/glass/rubber/chrome, hierarchical wheel/steering/suspension rig (eliminating `CAR_BAKED_ORIGIN` and `+0.06 m` lift).
     - Fix `neural-10d-v2` `volvo-xc70`: rescale from `2.0 m` to `4.73 m`, set `min_y = 0.0`, recompute `FRM1(3)` normals, bind 2048² PBR maps, rig wheels.
     - Separate `subaru-liberty` and `rover-4wd` into distinct paint/glass/tire/chrome materials (`rover-4wd` `> 3.5k` tris proper geometry).
     - UV-unwrap `jayco-1980s-vintage-camper`, bind real textures, upgrade octagonal wheels, add wheel + pop-top roof rig.
  5. **Structures & Civic Landmarks:** Upgrade `community-grounds-kit` beyond `480` tris with full UV V utilization (`> 70%`, not `5.4%`). Rebuild modular multi-material `canberra-parliament-house`, `SLV`, and `UniMelb` with tiled stone/brick UVs (eliminating `1 m/texel` stretch), real glazing/mullions, and zero z-fighting.
- **Verification (PowerShell 5.1):**
  - Automated `.10d` binary inspector over all 16 flagship assets verifying: `HOLO 0x0306`, `UV01`, `FRM1(3)`, `MAT1` with non-zero resident `>= 1024²` KTX2 digests, `base_color==[1,1,1,1]` & `roughness==1.0`, `|min_y| <= 0.01 m`, expected real-world bbox dimensions, `op=1,ds=true,wind=1` on all 5 trees, `SKL2` on humanoids/fauna, and wheel-rig child hierarchy on vehicles.
  - Render 4-view turntables via `synth` / `PortalGpu` for `HG-4` human visual acceptance.
- **Pitfalls & Re-plan Triggers:** Per `ecopunk/AGENTS.md`, record remaining open dossier IDs honestly; never claim a whole species/thing complete until Film, Open-World Game, and Cartoon derivatives + `art_approval` pass. External 3D conversions must validate against `source-asset-licensing.n3` via `synth_convert_3d`.

---

### `SOTA-12` — Slim Wire `.10d` & Two-Tier `AREF`/`IOVR`/`INST`/`MSHL` v2 Packaging (Wave 5A — Track A: Overnight Cloud)

- **Closes IDs:** `REQ-ASSET-02`, `REQ-ASSET-03`.
- **Owning Repos:** `hypermedia-production` (`compile_10d` / `svt_dag_cook`), `synth` (`cook-dag`, `h6-master-export`).
- **Exact Engineering Changes:**
  1. Split offline authoring sections (`SpatialIndex`, heavyweight `Topology` tables) out of runtime streaming `.10d` payloads into optional companion offline-master sidecars, cutting runtime wire size by **70–83%** and enforcing **`<= 15%` non-render overhead** on streamed `.10d` assets.
  2. Emit genuine two-tier `.10d` constituency (`AREF`, `IOVR`, `INST`) for multi-asset scenes/assemblies instead of flattening leaf meshes into monoliths.
  3. Emit watertight `MSHL` v2 meshlets, `ImpostorAtlas` far LODs, and `cook-dag` smallest-mip-first KTX2 pyramids (`H0..H6`), preserving mandatory `HOLO 0x0306` (`M64HoloRecord` + `EulerianWavefieldRecord`) sealing on every container.
- **Verification (PowerShell 5.1):**
  - `$env:CARGO_TARGET_DIR = 'c:\github\synth\target-0417'; Set-Location c:\github\synth; cargo test --bin synth cook_dag; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`
  - Binary size comparison on flagship `.10d` set confirming `>= 70%` wire reduction on bloated specimens (`macropus-giganteus`, `casuarina`, `cotter-bend-terrain`), `non_render_bytes / total_bytes <= 0.15`, and verified presence of `HOLO`, `AREF`/`IOVR`/`INST`, and `MSHL` v2.
- **Pitfalls & Re-plan Triggers:** Keep full offline masters intact inside editable open-master archives (`emit_open_master_manifest`); slimming applies strictly to runtime delivery derivatives.

---

### `SOTA-13A` — `qprod` Gates, Legacy Packer Retirement & Machine Verifier (Wave 5A — Track A: Overnight Cloud)

- **Closes IDs:** `REQ-GOV-04`, `ENF-10` (tooling/gates half).
- **Owning Repos:** `webizen-website` (`publication/publish.py`, `tooling/ci/verify_corpus_hmc.py`), `synth`.
- **Exact Engineering Changes:**
  1. Gate `publication/publish.py` on `synth qprod` Stage 9 + `synth-p64-forge` 4-view parity + `h6-master-export` Harding `< 3.0 Hz`.
  2. Retire ad-hoc Python packers (`ewm_pack.py`, `pack_civics_hmc.py`, `ewm_operator_skl1.py`, `apply_cotter_synth_v2_assets.py`).
  3. Build the automated machine-verifier CLI (`tooling/ci/verify_corpus_hmc.py`) that validates `ns.civics.au` manifests, KTX2/CRC/`TXVR 0x0412` sealing, absence of spurious terrain/river `SKL2`, and boot cartridge SHA-256 integrity, outputting JSON receipts to regenerate `docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md` (unit-tested in Track A against in-repo `.hmc`/`.10d` fixtures).
- **Verification:** Run `verify_corpus_hmc.py` against in-repo fixtures + negative tamper fixture (corrupted CRC / missing `HOLO` / bad SHA-256 must exit non-zero).

---

### `SOTA-13B` — Batch Corpus Migration (`eco-intent` + `poiesis`) & Cartridge Re-Seal (Wave 5B — Track B: Morning Local)

- **Closes IDs:** `REQ-ASSET-02`, `REQ-GOV-03`, `GATE-09`, `ENF-10`.
- **Owning Repos (Local Workstation Only):** `eco-intent` (220 repos), `poiesis` (204 repos), `synth`, `webizen-website` (`docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md`).
- **Exact Engineering Changes:**
  1. Run `synth upgrade-assets` (with Track A's `SOTA-02D` Deflate ZIP + `SOTA-12` slim-wire `AREF`/`IOVR`/`INST` support) in resumable checkpointed batches across all **220 `eco-intent` + 204 `poiesis`** repos:
     - Normalize `429/429` manifests to `https://ns.civics.au/`.
     - Strip spurious `SKL2` sections from static terrain/river containers.
     - Embed KTX2 mipmapped textures on terrain/river and repair all missing terrain/river texture digests (`albedo-river`, `albedo-road`, etc.).
     - Seal `TXVR 0x0412` and `.qar` backups for every upgraded bundle.
  2. Re-seal boot cartridge `cotter-field-study.cartridge.q42.yaml`, fixing `casuarina` & `anas-superciliosa` SHA-256 drift and populating `hmc_bundles` declaratively.
  3. Run `SOTA-13A`'s `tooling/ci/verify_corpus_hmc.py` across the full migrated corpus and regenerate `docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md` strictly from machine-verified JSON receipts (`ENF-10` — zero hand-checked `[x]` marks).
- **Verification (PowerShell 5.1):**
  - Automated JSON receipt confirms `429/429` manifests on `ns.civics.au`, `424/424` `.hmc` KTX2-ready & CRC-valid, `0` spurious terrain/river `SKL2`, `100%` boot cartridge SHA-256 pass.
- **Pitfalls & Re-plan Triggers:** Pause and report any individual repo with license/provenance ambiguity (`source-asset-licensing.n3`) rather than auto-overwriting it. Process in batches of 25–50 repos with resumable state files so crashes never lose progress.

---

### `SOTA-14A` — Decentralized `qualia://` Federation Code, Worker Config, Realm Unbundling & Cleanup (Wave 5A — Track A: Overnight Cloud)

- **Closes IDs:** `REQ-CORE-06`, `REQ-DECENT-01`, `REQ-DECENT-02`, `REQ-DECENT-03`, `REQ-ASSET-03`, `RUNTIME-01` (in-repo sites), `RUNTIME-10` (`civics_kit_hud.rs:366`), `ENF-07` (in-repo), `ENF-11`.
- **Owning Repo & Disjoint Files (`webizen-website`):**
  - All in-repo asset mount sites among the 19 `sha256: String::new()` occurrences (`hmc_zone_loader/entity_mount.rs:248`, `play/ambient_propulsion_streams.rs:141`, `play/celestial_stream.rs:227,297`, `play/era_vehicles.rs:241,252,267,282,298,311`, `play/local_asset_streams.rs:103,110,117,209,272`, `play/place_relocation.rs:51`, `proximity_scheduler/policy.rs:106,110,114`, `world_grid/wasm_stream.rs:67`)
  - `native/world-host/src/runtime/instruments/civics_kit_hud.rs:366`
  - `native/world-host/src/runtime/federation/` (new `< 400` LOC module: `hmc-kit` 4 KiB Merkle Range + signed `.q42` mirror directory + `qualia-qdnf` DID/PQC routing + local `:4242` `qualia-peer`/`qualia-solid-bridge` with Sanctuary Staging Quarantine `collect != activate`)
  - Cloudflare Worker + R2 config (`worker/`, `tooling/build_pages.py`)
  - `site/realms/`, `site/index.html`, `tooling/copy_aaa_review.py:76`, `tooling/native-host/build.ps1:49`
- **Exact Engineering Changes:**
  1. **Typed `VerifiedSha256` Conversion (`RUNTIME-01`, `ENF-07`):** Convert all in-repo `sha256: String::new()` sites to `SOTA-00`'s strongly typed non-zero `VerifiedSha256([u8; 32])` with real digests from in-repo manifests. For any entry pointing to an external `eco-intent`/`poiesis` asset not present on the cloud runner, read its digest declaratively from its signed manifest (zero empty-string fallback — remaining unsealed external asset digests finish in `SOTA-14B`).
  2. **4 KiB Merkle Range Streaming & Multi-Mirror Federation (`REQ-DECENT-01`, `REQ-DECENT-02`):**
     - Wire `hmc-kit` 4 KiB `ML-DSA-65` Merkle Range HTTP `206` streaming governed by `anvil-core::{hmc_streaming, p64_residency, maturity_gate}` (`< 15%` initial pull before first usable render).
     - Replace hardcoded `"Streamed 142 KiB of 37.7 MiB .hmc via HTTP 206"` in `civics_kit_hud.rs:366` with live `hmc-kit` byte counters.
     - Replace hardcoded GitHub org URL rewrites with signed `.q42` mirror directories + `qualia-qdnf` DID/PQC resolution + optional local `:4242` `qualia-peer` / `qualia-solid-bridge` (consent-gated, Sanctuary Staging Quarantine `collect != activate`, paraconsistent conflict preservation).
  3. **Cloudflare Worker + R2 Range Proxy Config (`REQ-ASSET-03`):** Expand Worker + R2 routing config to serve `/intenteco/*`, `/poiesis/*`, `assets.webizen.au/*`, and `.pmtiles` with `206 Partial Content` + `Cross-Origin-Resource-Policy: cross-origin` + `Access-Control-Allow-Origin` under `COEP: require-corp` / `COOP: same-origin`. Change `tooling/build_pages.py` to **fail loudly** on static files `>= 25 MiB` (routing them to R2) rather than silently deleting them.
  4. **Realm Unbundling & Workspace Cleanup:**
     - Split the 4 cloned Cotter realms into genuinely distinct `< 250 KB` Earth-anchored realms.
     - Prune 23 duplicate `catalog-*.q42`, 9 duplicate `camp-*.q42`, `1.31 MB` duplicate JSON, 12 stale parallel HTML entrypoints, and dead `site/world/spatial-audio-bridge.js`.
     - Fix `tooling/copy_aaa_review.py:76` (`public-construct.vibe` -> `public-field-atlas.vibe`) and `tooling/native-host/build.ps1:49` (generate signed `runtime-identity.q42.yaml`, removing dangling `runtime-identity.json` reference).
     - Update `site/index.html` version stamp from `v0.0.3.4+r7` to `0.0.41.7`.
- **Verification:** Local Range + failover + 1-byte Merkle tamper test against `tooling/world_server.py` (with real `COEP: require-corp` headers), asserting `206 Partial Content`, `CORP: cross-origin`, `< 15%` initial pull, automatic secondary mirror failover, and fail-closed rejection on tamper.

---

### `SOTA-14B` — Final External Asset Digest Sealing, R2 Publish & Strict Final Gate (Wave 5B — Track B: Morning Local)

- **Closes IDs:** `RUNTIME-01` (final 0-site sweep), `REQ-DECENT-01`, `ENF-07`, `ENF-11`.
- **Owning Repos (Local Workstation + R2):** `webizen-website`, published R2/mirror buckets (`assets.webizen.au`).
- **Exact Engineering Changes:**
  1. Populate final real `VerifiedSha256` digests from `SOTA-11` and `SOTA-13B` into every external `eco-intent`/`poiesis` manifest reference (`0` `sha256: String::new()` / `sha256: ""` globally across all 19 production sites).
  2. Upload upgraded `.hmc`/`.pmtiles` bundles to Cloudflare R2 / configured mirrors and verify live `206 Partial Content` + `CORP: cross-origin` + `COEP: require-corp` failover against the real bucket.
  3. Rebuild final `webizen_world_bg.wasm` and regenerate signed `runtime-identity.q42.yaml`.
- **Verification (PowerShell 5.1):**
  - `python tooling/ci/anti_mock_gate.py --strict-final; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }` -> asserts **0** `sha256: String::new()` / `sha256: ""`, **0** `C:\github\` / `Timeline.json` leaks, **0** forbidden vocabulary hits, and **100%** verified receipts.
- **Pitfalls & Re-plan Triggers:** Never embed private Cloudflare account tokens or API keys in committed configs; deploy R2/Worker only when Timothy explicitly authorizes publishing.

---

## 3. Complete Requirement & Defect Traceability Matrix

### 3.1 Master Requirements (`REQ-*`, 38/38 Covered)

| Requirement ID | Primary Closing Packet(s) | Acceptance Gate |
|---|---|---|
| `REQ-CORE-01` | `SOTA-00`, `SOTA-05`, `SOTA-08`, `SOTA-10` | Gate 1, 7 |
| `REQ-CORE-02` | `SOTA-03`, `SOTA-04`, `SOTA-05` | Gate 2, 3 |
| `REQ-CORE-03` | `SOTA-03`, `SOTA-04`, `SOTA-06` | Gate 2 |
| `REQ-CORE-04` | `SOTA-05`, `SOTA-06`, `SOTA-10`, `SOTA-14A` | Gate 4, 5 |
| `REQ-CORE-05` | `SOTA-05`, `SOTA-07`, `SOTA-14A` | Gate 2, 4 |
| `REQ-CORE-06` | `SOTA-14A` (isolated Chora boundary enforced throughout) | Gate 6 |
| `REQ-CORE-07` | `SOTA-05`, `SOTA-07`–`SOTA-14A` (`ENF-13` enforced across all new UI) | Gate 1, 2 |
| `REQ-EARTH-01` | `SOTA-01D`, `SOTA-06` | Gate 4 |
| `REQ-EARTH-02` | `SOTA-01C`, `SOTA-01D`, `SOTA-02B`, `SOTA-06`, `SOTA-07` | Gate 4 |
| `REQ-EARTH-03` | `SOTA-02B`, `SOTA-07` | Gate 4 |
| `REQ-EARTH-04` | `SOTA-07`, `SOTA-08` | Gate 4 |
| `REQ-EARTH-05` | `SOTA-01D`, `SOTA-02B`, `SOTA-08` | Gate 4 |
| `REQ-RENDER-01` | `SOTA-01C`, `SOTA-03` | Gate 2 |
| `REQ-RENDER-02` | `SOTA-01A`, `SOTA-01B`, `SOTA-04` | Gate 3 |
| `REQ-RENDER-03` | `SOTA-01B`, `SOTA-04` | Gate 3 |
| `REQ-RENDER-04` | `SOTA-05`, `SOTA-09` | Gate 2, 5 |
| `REQ-RENDER-05` | `SOTA-01B`, `SOTA-02D`, `SOTA-03`, `SOTA-11` | Gate 3, 6 |
| `REQ-SIM-01` | `SOTA-02A`, `SOTA-09` | Gate 5 |
| `REQ-SIM-02` | `SOTA-09` | Gate 5 |
| `REQ-SIM-03` | `SOTA-09` | Gate 5 |
| `REQ-SIM-04` | `SOTA-04` | Gate 3 |
| `REQ-RIG-01` | `SOTA-01A`, `SOTA-01C`, `SOTA-10` | Gate 5 |
| `REQ-RIG-02` | `SOTA-09`, `SOTA-10` | Gate 5 |
| `REQ-RIG-03` | `SOTA-02A`, `SOTA-10` | Gate 5 |
| `REQ-ASSET-01` | `SOTA-02D`, `SOTA-11` | Gate 6, 7 |
| `REQ-ASSET-02` | `SOTA-02C-1`–`SOTA-02C-3`, `SOTA-02D`, `SOTA-12`, `SOTA-13A`, `SOTA-13B` | Gate 6 |
| `REQ-ASSET-03` | `SOTA-03`, `SOTA-12`, `SOTA-14A`, `SOTA-14B` | Gate 2, 6 |
| `REQ-DECENT-01` | `SOTA-00`, `SOTA-14A`, `SOTA-14B` | Gate 1, 6 |
| `REQ-DECENT-02` | `SOTA-14A` | Gate 6 |
| `REQ-DECENT-03` | `SOTA-00`, `SOTA-07`, `SOTA-14A`, `SOTA-14B` | Gate 1, 6 |
| `REQ-UX-01` | `SOTA-04` | Gate 3 |
| `REQ-UX-02` | `SOTA-05` | Gate 2, 7 |
| `REQ-UX-03` | `SOTA-05` | Gate 2 |
| `REQ-UX-04` | `SOTA-05` | Gate 2 |
| `REQ-GOV-01` | `SOTA-05`, `SOTA-08`, `SOTA-13B` | Gate 4, 6 |
| `REQ-GOV-02` | `SOTA-05`, `SOTA-14A` | Gate 6 |
| `REQ-GOV-03` | `SOTA-00`, `SOTA-11`, `SOTA-13B` | Gate 1, 6 |
| `REQ-GOV-04` | `SOTA-00`, `SOTA-02C-1`–`SOTA-02C-3`, `SOTA-13A`, `SOTA-13B` | Gate 1, 7 |

### 3.2 Shader Bugs (`SHD-*`, 12/12 Covered)

| Shader Bug | Closing Packet(s) |
|---|---|
| `SHD-01` (Double ambient + Fresnel) | `SOTA-01A`, `SOTA-08` |
| `SHD-02` (White sunlight) | `SOTA-01A`, `SOTA-08` |
| `SHD-03` (Dead water refraction/bathymetry) | `SOTA-01B`, `SOTA-08` |
| `SHD-04` (Missing WebGL2 sRGB gamma) | `SOTA-01A` |
| `SHD-05` (Black WebGL2 IBL cubemaps) | `SOTA-01A`, `SOTA-01B` |
| `SHD-06` (WebGL2 strips skinning/PCF/LUT/maps) | `SOTA-01A`, `SOTA-01B` |
| `SHD-07` (Shadows/TAA forced OFF on iGPU/WebGL2) | `SOTA-04` |
| `SHD-08` (Unwired SOTA terrain/grass/fog/DDGI/glass) | `SOTA-04`, `SOTA-08` |
| `SHD-09` (Zero MSAA/A2C, `cull_mode: None`) | `SOTA-01B` |
| `SHD-10` (Tier-A Bloom skipped, double-threshold, dark `pbr_neutral_v1`) | `SOTA-01A`, `SOTA-01B` |
| `SHD-11` (`is_foliage=false` on trees) | `SOTA-01A`, `SOTA-02D`, `SOTA-08`, `SOTA-11` |
| `SHD-12` (Triple darkening & squared roughness) | `SOTA-01A`, `SOTA-02D`, `SOTA-11` |

### 3.3 Anti-Mock Ledger & Enforcement Rules (100% Covered)

| Ledger Group | Closing Packet(s) |
|---|---|
| `SKIRT-01`–`SKIRT-12` | `SOTA-00` (`SKIRT-02`/`SKIRT-03` real Rust replacements completed in `SOTA-09`; `SKIRT-12` real `prism` shader compilation completed in `SOTA-01A`/`SOTA-01B`/`SOTA-04`) |
| `MOCK-01`–`MOCK-03` | `SOTA-00` (retire fakes & move concept JPEGs); `SOTA-09` (real compiled `SpaceTaxiSession` test); `SOTA-13A`/`SOTA-13B` (real headed evidence) |
| `GATE-01`–`GATE-09` | `SOTA-00` (`GATE-01`–`GATE-08` rewritten/fixed; `GATE-09` un-checked until machine receipts pass in `SOTA-13B`) |
| `RUNTIME-01` | `SOTA-00` (`VerifiedSha256` type), `SOTA-14A` (in-repo sites), `SOTA-14B` (all 19 sites globally = `0`) |
| `RUNTIME-02`, `RUNTIME-03`, `RUNTIME-05` | `SOTA-04` |
| `RUNTIME-04` | `SOTA-03` |
| `RUNTIME-06`, `RUNTIME-07` | `SOTA-05` |
| `RUNTIME-08` | `SOTA-07` |
| `RUNTIME-09` | `SOTA-06` |
| `RUNTIME-10` | `SOTA-10` (X-Ray), `SOTA-14A` (`civics_kit_hud.rs:366` real byte counter) |
| `RUNTIME-11` | `SOTA-05` (`q42_admit`), `SOTA-07` (`gis_ingest`, buildings, river, roads) |
| `ENF-01`–`ENF-12` | `SOTA-00` (gate & CI foundation); continuously enforced through `SOTA-14B` and `CP-5B` |

---

## 4. Cross-Repo Pinning, Local `[patch]` Protocol & Release Checkpoints

### 4.1 Active Development vs. Release Pinning

During active Wave 1–Wave 4 development, **do not push half-finished upstream commits just to test integration**. Use temporary local `[patch]` overrides in the consuming repository's `Cargo.toml` (e.g., `webizen-website/native/world-host/Cargo.toml` pointing to `../../../anvil/crates/*`, `../../../etalon/crates/*`, `../../../qualiaDB/crates/*`).

Before **every** release checkpoint push (only when Timothy explicitly authorizes pushing), **remove all temporary sibling `[patch]` tables**, update exact `rev = "<sha>"` pins in strict DAG order, re-run verification, and push without `Co-authored-by` trailers:

1. **`CP-1` (Track A — After Wave 1):** `license` / `anvil` (if touched) -> `etalon` (pin `anvil`) -> `qualiaDB` (pin `anvil`, `etalon`; **zero sibling `[patch]`**) -> `hypermedia-production` (pin `etalon`, `qualiaDB`) -> `synth` (pin `etalon`, `qualiaDB`, `hypermedia-production`).
2. **`CP-2` (Track A — After Wave 2):** `webizen-website` pins `CP-1` SHAs, rebuilds `webizen_world_bg.wasm`, regenerates signed `runtime-identity.q42.yaml`, saves `artifacts/overnight-review/wave-2/` (`HG-1` review).
3. **`CP-3` (Track A — After Wave 3):** `webizen-website` + `data-pack-builder` commit verified real DEM/PMTiles manifests and multi-place tests, saves `artifacts/overnight-review/wave-3/` (`HG-2` review).
4. **`CP-4` (Track A — After Wave 4):** `webizen-website` commits physics, vehicles, `CameraDirector`, `SKL2`, ethology, and real X-Ray passes, saves `artifacts/overnight-review/wave-4/` (`HG-3` review).
5. **`CP-5A` (Track A — After Wave 5A):** Cloud track completes `SOTA-12`, `SOTA-13A`, `SOTA-14A` with adversarial `MAJOR = 0` sign-off and overnight review bundle ready for morning inspection.
6. **`CP-5B` (Track B — Morning Local After Wave 5B / `HG-1`–`HG-4`):** Batch `eco-intent` + `poiesis` upgraded `.hmc`/`.10d` assets (`SOTA-11`, `SOTA-13B`) published to R2/mirrors (`SOTA-14B`) -> `webizen-website` final `0.0.41.7` pins, clean `site/`, signed `runtime-identity.q42.yaml`, `anti_mock_gate.py --strict-final` exit `0`.

### 4.2 Explicit Human Visual & Experience Sign-Off Gates (`HG-1`–`HG-4`)

| Gate | Required Live Captures (Never Concept Art / Offline Renders) | Approval Criteria (Timothy `art_approval`) |
|---|---|---|
| **`HG-1`** (End Wave 2) | Desktop WebGPU (`1440×900`), Desktop WebGL2 (`1440×900`), Mobile Portrait (`390×844`), Mobile Landscape (`844×390`) | Clean sunlit daylight boot (no Frame-2 barren unveil or Tron void), WebGPU/WebGL2 material+shadow+IBL parity, zero HUD overlaps, Sound & Clean View accessible on mobile, smooth Right-Drag/`Q`/`E` |
| **`HG-2`** (End Wave 3) | Live captures at Cotter Bend (Dawn, Midday, Golden Hour, Night), Talbingo, Omeo 1834, Sydney | Real distinct topography & biomes, `<= 2 cm` tree/building grounding, crisp close-up terrain splats, refractive flowing water, atmospheric aerial haze & ephemeris sky |
| **`HG-3`** (End Wave 4) | Motion sequences / paired before-after stills of driving (spinning/steering wheels + trailer), dismount anywhere, under-bridge walk, `>= 50` animated `SKL2` actors, Rhizosphere X-Ray | Responsive vehicle physics & zero-lag cockpit, natural wall slide, fluid `SKL2` animation & slope IK, believable wildlife ethology, genuine underground root geometry |
| **`HG-4`** (End Wave 5) | Close-up hero inspection of all 5 trees, kangaroo, duck, explorer, Passat, Volvo, Jayco, grounds kit, Parliament House/SLV/UniMelb (WebGPU + WebGL2 + mobile) | Natural non-plastic foliage cards, crisp `1024²–2048²` PBR/AO/normal detail, grounded pivots (`min_y=0.0`), zero plinths/giant ducks/tiny cars, honest dossier status |

---

## 5. Subagent Dispatch & Sizing Guide

Use this table to authorize execution wave-by-wave (or combine Wave 0 + Wave 1):

| Packet | Wave | Track | Parallel Group | Model Tier | Target Repo(s) | Primary Verification Command | Gate Type |
|---|---|---|---|---|---|---|---|
| `SOTA-00` | 0 | Cloud (Track A) | G0 (solo) | `pro` | `webizen-website` | `python tooling/ci/anti_mock_gate.py --strict-wave0` | Automated + Adversarial (`A0`) |
| `SOTA-01A` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `etalon` | `cargo test -p etalon-render --lib` | Automated + `prism` (`CP-1`) |
| `SOTA-01B` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `qualiaDB` | `cargo check -p qualia-core-db --target wasm32-unknown-unknown --no-default-features` + `render::portal` tests | Automated (`CP-1`) |
| `SOTA-01C` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `qualiaDB` | `cargo test -p qualia-core-db --lib render::portal::slot_residency` + `skinning` | Automated (`CP-1`) |
| `SOTA-01D` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `qualiaDB` | `cargo check -p qualia-geospatial --target wasm32-unknown-unknown --no-default-features` + `webizen-render` | Automated (`CP-1`) |
| `SOTA-02A` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `etalon` | `cargo test -p etalon-sim --lib` + `wasm32` check | Automated (`CP-1`) |
| `SOTA-02B` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `hypermedia-production` | `cargo test -p locus-geospatial-codecs` + `terrain-erosion-solvers` | Automated (`CP-1`) |
| `SOTA-02C-1` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `hypermedia-production` | `cargo test -p asset-production-vibe vol3_pillar13` + zero `6x6`/stub check | Automated (`CP-1`) |
| `SOTA-02C-2` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `hypermedia-production` | `cargo test -p asset-production-vibe vol2_pillars` + zero `6x6`/stub check | Automated (`CP-1`) |
| `SOTA-02C-3` | 1 | Cloud (Track A) | G1 (parallel) | `pro` | `hypermedia-production` | `cargo test -p asset-production-vibe vol3_pillar14; vol3_pillar15; vol3_pillar16; hero_materials` | Automated (`CP-1`) |
| `SOTA-02D` | 1 | Cloud (Track A) | G1 (parallel) | `flash` / `pro` | `synth` | `CARGO_TARGET_DIR=.../target-0417 cargo test --bin synth auto_realism; cargo test --bin synth upgrade_hmc` | Automated (`CP-1`) |
| `SOTA-03` | 2 | Cloud (Track A) | G2a (first) | `pro` | `webizen-website` | WASM build + `wasm-opt -Oz` + `verify_dual_backend.mjs` (boot/worker/slots) | Automated (`CP-2` / `HG-1`) |
| `SOTA-04` | 2 | Cloud (Track A) | G2b (parallel) | `pro` | `webizen-website` | `verify_dual_backend.mjs` (WebGPU + WebGL2 + Harding + telemetry) | Automated (`CP-2` / `HG-1`) |
| `SOTA-05` | 2 | Cloud (Track A) | G2b (parallel) | `pro` | `webizen-website` | Recovery fault-injection + controls/HUD Playwright suite + live `.vibe` check | Automated (`CP-2` / `HG-1`) |
| `SOTA-06` | 3 | Cloud (Track A) | G3a (first) | `pro` | `webizen-website` | Host `cargo test` datum drift (`0 m`) & `50 km` rebase (`< 1 mm`) | Automated (`CP-3`) |
| `SOTA-07` | 3 | Cloud (Track A) | G3b (parallel) | `pro` | `webizen-website`, `data-pack-builder` | 4-place WGS84 Playwright GIS gate (`ENF-09`) + `0` pre-consent external reqs | Automated (`CP-3` / `HG-2`) |
| `SOTA-08` | 3 | Cloud (Track A) | G3b (parallel) | `pro` | `webizen-website` | Dawn/Midday/Golden/Night water + splat + ephemeris sky captures | Automated (`CP-3` / `HG-2`) |
| `SOTA-09` | 4 | Cloud (Track A) | G4 (parallel) | `pro` | `webizen-website` | `etalon-sim` physics/vehicle/camera tests + pixel-diff driving suite | Automated (`CP-4` / `HG-3`) |
| `SOTA-10` | 4 | Cloud (Track A) | G4 (parallel) | `pro` | `webizen-website` | `>= 50` `SKL2` GPU actor FPS + IK reset + ethology + X-Ray tests | Automated (`CP-4` / `HG-3`) |
| `SOTA-12` | 5A | Cloud (Track A) | G5a (parallel) | `pro` | `hypermedia-production`, `synth` | `cook_dag` + binary overhead `<= 15%` & `AREF`/`IOVR`/`INST`/`MSHL` check | Automated (`CP-5A`) |
| `SOTA-13A` | 5A | Cloud (Track A) | G5a (parallel) | `pro` | `webizen-website`, `synth` | `verify_corpus_hmc.py` positive + tamper tests & packer retirement | Automated (`CP-5A`) |
| `SOTA-14A` | 5A | Cloud (Track A) | G5a (parallel) | `pro` | `webizen-website` | Local Range/COEP/failover/tamper + realm unbundling + cleanup | Automated (`CP-5A`) |
| `SOTA-11` | 5B | Local (Track B) | G5b (first) | `pro` | `eco-intent`, `poiesis`, `synth` | `.10d` binary realism verifier + 4-view turntables | Automated + `HG-4` |
| `SOTA-13B` | 5B | Local (Track B) | G5b (second) | `flash` (batch) + `pro` (coord) | `eco-intent`, `poiesis`, `synth`, `webizen-website` | `synth upgrade-assets` + `verify_corpus_hmc.py` (`429/429` `ns.civics.au`, `424/424` KTX2) | Automated (`CP-5B`) |
| `SOTA-14B` | 5B | Local (Track B) | G5b (final) | `pro` | `webizen-website`, R2/mirrors | `anti_mock_gate.py --strict-final` + live R2/Range/Merkle failover | Automated + `CP-5B` & `HG-4` |

---

## 6. Post-`0.0.41.7` Follow-On Queue — Track C (`0.0.41.8` / `0.0.42.0`)

Strictly **queued after Track A and Track B (`SOTA-11`, `SOTA-13B`, `SOTA-14B`, `HG-1`–`HG-4`, `CP-5B`) complete**:

- Master checkable Track C register (`Phase R1`–`Phase R5`, 28 disjoint packets, 10 locked architectural decisions): [`TODO-POST-0.0.41.7-RENDERING-PLAYER-AND-QMSH-V2.md`](TODO-POST-0.0.41.7-RENDERING-PLAYER-AND-QMSH-V2.md)
- Normative Standardized Player & Zero-Trust VibeScript Effects Plan (Revision 6): [`RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md`](RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md)
- Normative `QMSH v2` (`b"QMS2"`, `SectionType = 25`) Bit-Level Mesh Compression Spec: [`QMSH-V2-BIT-LEVEL-SPEC.md`](QMSH-V2-BIT-LEVEL-SPEC.md)
