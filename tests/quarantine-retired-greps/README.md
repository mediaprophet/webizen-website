# Quarantined Retired Behavioral Grep Tests (`SKIRT-01`–`SKIRT-11` / `ENF-01`)

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**

This folder archives the historical `tests/ewm/_rust_src.py` helper and 11 Python files that asserted Rust source-code substrings (`assert "fn ..." in read_rust_module(...)`) or re-implemented ad-hoc Python approximations of Rust host logic instead of executing compiled Rust or live HTTP/browser behavior.

## Pytest Exclusion & Anti-Mock Gate

- Excluded from active `pytest` discovery via `pytest.ini` (`norecursedirs = quarantine-retired-greps ...`) and `tests/conftest.py` (`collect_ignore_glob`).
- `tooling/anti_mock_gate.py` fails closed (`ENF-01` / `ENF-02`) if `_rust_src` is imported or if `.rs` behavioral substring assertions appear in any active `pytest` file outside this archive.

## Real Executable Replacements in `tests/ewm/`

| Quarantined File | Defect ID | Active Executable Replacement |
|---|---|---|
| `living-world/test_play_mode.py` | `SKIRT-01` | `tests/ewm/living-world/test_play_mode.py` (compiled `pack_host::macros` SPARQL `actions_about_group_query` + `LocomotionCore` tests) |
| `living-world/test_hitch_proximity.py` | `SKIRT-02` | `tests/ewm/living-world/test_hitch_proximity.py` (compiled `pack_host::macros::tests::hitch_when_far_is_refused_without_special_case_ids` + real `camp.q42` execution) |
| `living-world/test_unhitch_p1.py` | `SKIRT-03` | `tests/ewm/living-world/test_unhitch_p1.py` (compiled `pack_host::macros::tests::unhitched_steer_skips_standing_groups` + `camp.q42` steer test) |
| `living-world/test_compose_window_place.py` | `SKIRT-04` | `tests/ewm/living-world/test_compose_window_place.py` (compiled `pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows`) |
| `qualification/test_gis.py` | `SKIRT-05` | `tests/ewm/qualification/test_gis.py` (compiled `pack_host::gis_join::tests` + `pack_host::ocs_frames::tests_core` + Draft 2020-12 GIS schema check) |
| `qualification/test_selection.py` | `SKIRT-06` | `tests/ewm/qualification/test_selection.py` (compiled `pack_host::gis_join::tests::overlapping_entries_windows_to_max_window` + `catalog.q42` window verification) |
| `qualification/test_ingest.py` | `SKIRT-07` | `tests/ewm/qualification/test_ingest.py` (compiled `pack_host::gis_ingest::tests` + `pack_host::consent::tests` default-deny egress gate) |
| `qualification/test_opfs.py` | `SKIRT-08` | `tests/ewm/qualification/test_opfs.py` (compiled `pack_host::journal::tests::enforces_local_private_opfs_storage_scope_and_rejects_cloud_scope` + `packages/current.json` SHA-256 verification) |
| `qualification/test_download.py` | `SKIRT-09` | `tests/ewm/qualification/test_download.py` (real `packages/current.json` & `packages/download/first-paint.json` SHA-256 byte-integrity + live `world_server` HTTP download test) |
| `qualification/test_range.py` | `SKIRT-10` | `tests/ewm/qualification/test_range.py` (live `tooling/world_server.py` `HTTP 206 Partial Content` + `416 Range Not Satisfiable` + `CORS` byte-exact verification + `qualia-core-db` `fetch_range_wasm` tests) |
| `rollback/test_flag_off.py` | `SKIRT-11` | `tests/ewm/rollback/test_flag_off.py` (live `world_server` `/publication/reading.html` no-JS/no-GPU fallback HTTP 200 & structural check + `streaming.default == false` invariant) |
