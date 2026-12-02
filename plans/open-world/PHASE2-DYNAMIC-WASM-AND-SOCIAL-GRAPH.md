# Webizen Open-World Phase 2 — Dynamic `.hmc`/`.10d`/`.q42`/`.vibe` WASM Runtime & Social-Graph Multi-World Federation (`OW-15`–`OW-21`)

> **Copyright (c) 2026 Timothy Charles Holborn** — `CC BY-NC-ND 4.0` (`LICENSE`, `LICENSE-QUALIA`).
> **Builds Directly On:** Phase 1 (`OW-00`–`OW-14`, completed & verified in `plans/open-world/OPEN-WORLD-DRIVING-PLAN.md`).

---

## 1. Mission & Architectural Principle

Eliminate static per-page asset/story coupling and generalize Webizen's unified open world from a single-player experience into a **consented, federated multi-participant world anchored on the Webizen social graph**:

1. **Zero-Hardcoded-Content WASM Host (`OW-15`–`OW-17`):**
   - `webizen_world.wasm` dynamically streams **`.hmc` (QBDL)** and **`.10d` v2** assets on demand into `QualiaPortal` for vehicles, campers, caravans, stations, terrain tiles, and contributor buildings — zero static vehicle entries required in `scene.json`.
   - Every World Pack's **`.q42`** volume is decoded natively inside WASM via `WasmSliceQ42Reader` / `QuinIndex` to feed live RDF triples, SPARQL queries, and **SHACL / Deontic / N3** logic gates.
   - Every World Pack's **`.vibe`** module is loaded and evaluated inside `World.host: PoetSnapshot` (`eval_fn`) for narratives, jobs, missions, tasks, rig mechanics, budgets, and live state updates — with **zero Rust rebuilds**.
2. **Consented Social-Graph Multi-World Composition (`OW-18`–`OW-21`):**
   - Any participant, community ground, council, or local group can author and host a signed **`world-contribution/v1`** fragment (`.q42` graph + `.hmc`/`.10d` assets + optional `.vibe` interactive script) from their local OPFS, Solid-compatible Databox, or Webizen pod.
   - **Default-Deny Privacy:** Default page boot makes **zero** external social-graph or peer requests. Subscribing to a peer, community ground, or commons graph mounts their world elements into the unified 3D viewport only after explicit visitor consent, cryptographic/SHA-256 verification, SHACL/Deontic stewardship checks, and strict per-contributor triangle/byte caps.
   - **Paraconsistent Multi-Author Stewardship:** Competing proposals or disputed claims (e.g., two community designs for a bay or contested testimony) are preserved side-by-side via paraconsistent graphs rather than silently overwritten by Last-Write-Wins CRDTs.
   - **Async-First Cooperative Play → Optional Opt-In Live Presence:** Asynchronous signed `.q42` proposals, camp setups, repair receipts, and field observations merge first across shared community boards; an optional, explicitly peer-scoped presence channel (WebRTC/relay) lets trusted friends drive or build together live without ever broadcasting private location by default.

---

## 2. Architecture Flow

```mermaid
flowchart TB
    subgraph Authors["Distributed Contributors (Zero Central Surveillance)"]
        A1["Visitor Local Pod / OPFS\n(My Camp, Journal, Proposals)"]
        A2["Trusted Peer / Friend Pod\n(Signed world-contribution/v1)"]
        A3["Community Ground / Council Commons\n(Civics Bays, Budgets, Microgrid)"]
        A4["Public Domain Packs\n(Civics Welfare · QualiaDB Demos · Ecopunk)"]
    end

    subgraph Admission["WASM Admission & Logic Gate (native/world-host)"]
        G1["Consent Ledger\n(Default-Deny External)"]
        G2["SHA-256 + QECP Signature +\nPer-Contributor Tri/Byte Budget"]
        G3["WasmSliceQ42Reader + QuinIndex\nSHACL / Deontic / Paraconsistent"]
        G4["PoetSnapshot (VibeScript)\nNarratives · Jobs · Missions · Updates"]
    end

    subgraph Unified["Unified 3D Viewport (QualiaPortal + Etalon)"]
        U1["Dynamic .hmc (QBDL) & .10d\nStreaming & Live Instance Transforms"]
        U2["Attribution & Layer Inspector\n(Click any item: Author, Licence, Toggle/Mute)"]
        U3["Opt-In Peer Presence\n(Trusted Friends' Vehicles & Campers)"]
    end

    A1 & A2 & A3 & A4 --> G1 --> G2 --> G3 & G4
    G3 & G4 --> U1 --> U2
    G1 -.->|"Explicit Peer Opt-In Only"| U3 --> U1
```

---

## 3. Subagent Work Packets (`OW-15`–`OW-21`, Waves 6–8)

### Wave 6 — Dynamic WASM Host (`.hmc`/`.10d` + `.q42` + `.vibe`) (Executed Now)
- **`OW-15` — Dynamic `.hmc` (QBDL) & `.10d` Asset Mounting in WASM (`rust-world-streaming`, Strong)**
  - Implement `DynamicAssetMount` in `native/world-host/src/runtime/dynamic_world.rs` supporting runtime fetch, SHA-256 + `admission::check`, per-source triangle/byte cap enforcement, and dynamic `portal.load_scene_assets` + `instances::bind_resident` mounting for vehicles, campers, stations, and social contributions.
- **`OW-16` — Native `.q42` RDF/Logic & `.vibe` VibeScript Pack Evaluator (`rust-driving-sim`, Strong)**
  - Decode each loaded pack's `.q42` volume via `WasmSliceQ42Reader` / `QuinIndex` inside WASM, record live triple/predicate statistics, and load/evaluate each pack's `.vibe` module via `World.host: PoetSnapshot` (`eval_fn`) for budget/mission/task/update computation.
- **`OW-17` — WASM-Authoritative Pack, Role, Decision & OPFS Journal Bridge (`coordinator`, Strong)**
  - Wire `WorldPackRegistry`, `civics_sim::evaluate_decision`, `LocalFieldJournal`, `DynamicWorldHost`, and `SocialContributionRegistry` directly into `play.rs`, handling `webizen:pack-select`, `webizen:role-select`, `webizen:decision-propose` → `webizen:decision-receipt`, `webizen:contribution-mount`, and `webizen:contribution-unmount` authoritatively from Rust/WASM.

### Wave 7 — Social-Graph World Contributions & Consented Federation (Parallel)
- **`OW-18` — Social-Graph Contribution Registry & Stewardship Gate (`rust-driving-sim`, Strong)**
  - Enforce `schemas/open-world/world-contribution.schema.json` (`webizen.world-contribution/v1`), per-contributor triangle/byte quotas (e.g., `<= 25,000` tris & `<= 4 MiB` per peer fragment on Tier B), Deontic host-agreement checks for shared ground bays, and paraconsistent preservation of competing proposals.
- **`OW-19` — Social-Graph Explorer, Peer Subscription & "Share My Spot" UI (`ux-radar-hud`, Fast)**
  - Build `site/world/social-graph-ui.js` (`S` key / Social Graph drawer):
    - Subscribe/unsubscribe to peer DID / `.q42` contribution manifests with explicit host & licence disclosure.
    - Toggle visibility per contributor, inspect provenance/licence of any contributed object on click, one-click Mute/Unmount.
    - **"Publish Local World Fragment"**: package your current camp placement, Field Journal notes, or Civics proposal into a signed local `world-contribution/v1` `.json` + `.n3`/`.q42` bundle exported from OPFS for sharing via Solid Databox / static host / peer link.
- **`OW-20` — Community Commons Seed Contributions & Cooperative Multi-Person Scenarios (`content-assets-activities`, Fast)**
  - Author 3 sample peer/community contributions under `data/ewm/contributions/` (e.g., *Ada's Solar Repair Bench*, *Cotter Catchment Water-Quality Sensor*, *Community Grounds Draft Bay Layout B — Competing Proposal*) proving multi-contributor viewport layering, provenance inspection, and paraconsistent proposal review with zero central server.

### Wave 8 — Opt-In Live Peer Presence & Multi-User QA Gate (Serial)
- **`OW-21` — Opt-In Peer-Scoped Presence Bridge & Phase 2 QA Gate (`qa-open-world-gate`, Strong)**
  - Implement optional, explicitly peer-consented presence relay adapter (`site/world/peer-presence.js`, default-off, `0` packets before opt-in) for seeing trusted peers' vehicles/campers moving smoothly on the radar and 3D world, plus end-to-end Chrome QA (`tests/open-world/verify_phase2_dynamic_social.mjs`) verifying:
    1. WASM-authoritative `.q42` + `.vibe` pack execution (`window.__webizenDynamicWorld` receipt shows live `.q42` quin count + `PoetSnapshot` `.vibe` eval result).
    2. Dynamic `.hmc`/`.10d` asset mounting & rig switching with zero static hardcoding.
    3. Mounting & unmounting `world-contribution/v1` peer fragments with per-contributor budget enforcement, paraconsistent competing proposals, and `0` external calls before consent.
