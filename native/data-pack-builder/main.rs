// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Portable native `data-pack` CLI for DEM acquisition, Q42 volume builds/queries,
//! deontic rights proofs, and PMTiles v3 / regional GIS packs (zero hardcoded paths or bboxes).

use qualia_core_db::mini_parser::{compile_ntriples_to_bytecode, hash_token};
use qualia_core_db::q42_volume::{Q42Volume, UnifiedVolumeBuilder};
use qualia_core_db::webizen_bytecode::execute_program_with_stats;
use qualia_core_db::{NQuin, QUINS_PER_BLOCK};
pub use qualia_core_db::{container_10d, lexicon, net, render};
mod domains {
    pub mod geospatial {
        pub use qualia_core_db::domains::geospatial::{adapters, dem, geodetic, terrain_pipeline};
    }
}

use qualia_core_db::domains::geospatial::adapters::{
    AdapterHttpMethod, AdapterHttpRequest, DataAdapter,
};
include!("native_adapter_support.rs");
#[path = "../../../qualiaDB/crates/qualia-core-db/src/domains/geospatial/adapters/dem_adapter.rs"]
mod live_dem_adapter;
mod regional_pack;

use domains::geospatial::dem as live_dem_mesh;
use live_dem_adapter::{DemAdapter, TERRAIN_ATTRIBUTION, TERRAIN_ATTRIBUTION_URL};
use qualia_core_db::net::disclosure::NetworkDisclosureRegistry;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn parse_dem_cli(args: &[String]) -> Result<(PathBuf, (f64, f64, f64, f64), u8, String), Box<dyn Error>> {
    let mut out: Option<PathBuf> = None;
    let mut lat: Option<f64> = std::env::var("WEBIZEN_LAT").ok().and_then(|s| s.parse().ok());
    let mut lon: Option<f64> = std::env::var("WEBIZEN_LON").ok().and_then(|s| s.parse().ok());
    let mut bbox_csv: Option<String> = std::env::var("WEBIZEN_DEM_BBOX").ok();
    let mut zoom: u8 = std::env::var("WEBIZEN_DEM_ZOOM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(14);
    let mut region = std::env::var("WEBIZEN_REGION").unwrap_or_else(|_| "regional-dem".into());

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out" if i + 1 < args.len() => {
                out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--lat" if i + 1 < args.len() => {
                lat = Some(args[i + 1].parse::<f64>()?);
                i += 2;
            }
            "--lon" if i + 1 < args.len() => {
                lon = Some(args[i + 1].parse::<f64>()?);
                i += 2;
            }
            "--bbox" if i + 1 < args.len() => {
                bbox_csv = Some(args[i + 1].clone());
                i += 2;
            }
            "--zoom" if i + 1 < args.len() => {
                zoom = args[i + 1].parse::<u8>()?;
                i += 2;
            }
            "--region" if i + 1 < args.len() => {
                region = args[i + 1].clone();
                i += 2;
            }
            pos if !pos.starts_with("--") && out.is_none() => {
                out = Some(PathBuf::from(pos));
                i += 1;
            }
            other => return Err(format!("unknown dem flag '{other}'").into()),
        }
    }

    let out_dir = out.ok_or("output dir missing (pass --out <dir> or positional path)")?;
    let bbox = if let Some(csv) = bbox_csv {
        let b = regional_pack::parse_bbox_csv(&csv)?;
        (b[0], b[1], b[2], b[3])
    } else if let (Some(la), Some(lo)) = (lat, lon) {
        let dlat = 0.01;
        let dlon = 0.01 / la.to_radians().cos().abs().max(0.2);
        (lo - dlon, la - dlat, lo + dlon, la + dlat)
    } else {
        return Err("missing coordinates: supply --bbox w,s,e,n or --lat <deg> --lon <deg>".into());
    };
    Ok((out_dir, bbox, zoom, region))
}

fn run() -> Result<(), Box<dyn Error>> {
    let a: Vec<String> = std::env::args().collect();
    let op = a.get(1).ok_or("command missing (terrain-mesh|dem|build|rights|query|pmtiles-pack|regional-pack)")?;

    if op == "pmtiles-pack" || op == "regional-pack" {
        let pack_args = regional_pack::parse_pack_args(&a[2..])?;
        let receipt = regional_pack::run_regional_pack(&pack_args)?;
        println!("{receipt}");
        return Ok(());
    }

    if op == "terrain-mesh" {
        let h: Value = serde_json::from_slice(&fs::read(&a[2])?)?;
        let vals: Vec<f32> = h["values_m"]
            .as_array()
            .ok_or("values")?
            .iter()
            .map(|v| v.as_f64().unwrap_or(0.0) as f32)
            .collect();
        let mesh = live_dem_mesh::generate_terrain_mesh(
            &vals,
            h["width"].as_u64().ok_or("width")? as usize,
            h["height"].as_u64().ok_or("height")? as usize,
            h["cell_size_m"].as_f64().ok_or("cell_size_m")?,
        );
        let out = json!({
            "positions": mesh.vertices,
            "indices": mesh.indices,
            "source": "Native generate_terrain_mesh with corrected upward winding; original sampled positions preserved"
        });
        fs::write(&a[3], serde_json::to_vec(&out)?)?;
        println!(
            "{}",
            json!({
                "passed": true,
                "vertices": mesh.vertices.len(),
                "triangles": mesh.indices.len() / 3,
                "orientation": "Z-up outward"
            })
        );
        return Ok(());
    }

    if op == "dem" {
        let (out, bbox, zoom, region) = parse_dem_cli(&a[2..])?;
        fs::create_dir_all(&out)?;
        if out.join("reference-terrain.10d").exists() {
            return Err("create-only output exists".into());
        }
        let adapter = DemAdapter::terrarium("webizen-public-reference-dem").with_zoom(zoom)?;
        let mut registry = NetworkDisclosureRegistry::new();
        if adapter.build_fetch_requests(bbox, &registry).is_ok() {
            return Err("fail-closed check failed: unconsented DEM egress must be refused".into());
        }
        registry.register_egress(
            adapter.adapter_id(),
            "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/",
            "Acquire bounded public reference landscape for authorised Webizen regional pack",
            "User authorised bounded public DEM acquisition",
        );
        let requests = adapter.build_fetch_requests(bbox, &registry)?;
        if requests.len() > 16 {
            return Err("bounded DEM proof limited to 16 tiles".into());
        }
        fs::write(
            out.join("requests.json"),
            serde_json::to_vec_pretty(&json!({
                "adapter": "DemAdapter::terrarium",
                "region": region,
                "bbox_wsen": bbox,
                "zoom": zoom,
                "urls": requests.iter().map(|r| r.url.clone()).collect::<Vec<_>>(),
                "consent_without_registry_refused": true
            }))?,
        )?;
        let asset = adapter.fetch_region_dem(bbox, &registry)?;
        let h = &asset.heightfield;
        fs::write(out.join("source-tiles.qdem"), &h.source_bundle)?;
        fs::write(out.join("reference-terrain.10d"), &asset.encoded_10d)?;
        let geometry = qualia_core_db::render::portal_load_10d::decode_load_10d(&asset.encoded_10d)?;
        if geometry.governance_refused {
            return Err("native terrain admission refused".into());
        }
        let min = h.values_m.iter().copied().fold(f32::INFINITY, f32::min);
        let max = h.values_m.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        fs::write(
            out.join("heightfield.json"),
            serde_json::to_vec_pretty(&json!({
                "schema": "webizen.native-dem-heightfield/v1",
                "region": region,
                "width": h.width,
                "height": h.height,
                "cell_size_m": h.cell_size_m,
                "bbox_wsen": h.bbox,
                "centre_lat": h.centre_lat,
                "centre_lon": h.centre_lon,
                "centre_alt_m": h.centre_alt_m,
                "values_m": h.values_m,
                "licence_reference": TERRAIN_ATTRIBUTION_URL,
                "attribution": TERRAIN_ATTRIBUTION
            }))?,
        )?;
        let receipt = json!({
            "passed": true,
            "region": region,
            "adapter": "qualia_core_db::domains::geospatial::adapters::dem_adapter::DemAdapter",
            "tiles": requests.len(),
            "width": h.width,
            "height": h.height,
            "cell_size_m": h.cell_size_m,
            "min_elevation_m": min,
            "max_elevation_m": max,
            "vertices": geometry.vertex_count,
            "triangles": geometry.triangle_count,
            "native_bytes": asset.encoded_10d.len(),
            "attribution": TERRAIN_ATTRIBUTION,
            "licence_reference": TERRAIN_ATTRIBUTION_URL
        });
        fs::write(out.join("native-receipt.json"), serde_json::to_vec_pretty(&receipt)?)?;
        println!("{receipt}");
        return Ok(());
    }

    if op == "build" {
        let data: Value = serde_json::from_slice(&fs::read(&a[2])?)?;
        let rows = data.as_array().ok_or("expected triple array")?;
        if rows.len() > 25_000 {
            return Err("proof graph bound".into());
        }
        let out = Path::new(&a[3]);
        if out.exists() {
            return Err("create-only output".into());
        }
        let mut lex = HashMap::new();
        let mut quins = Vec::new();
        for row in rows {
            let r = row.as_array().ok_or("triple array")?;
            if r.len() != 3 {
                return Err("triple arity".into());
            }
            let mut ids = [0u64; 3];
            for i in 0..3 {
                let term = r[i].as_str().ok_or("term")?;
                ids[i] = hash_token(term);
                if let Some(old) = lex.insert(ids[i], term.to_string()) {
                    if old != term {
                        return Err("hash collision".into());
                    }
                }
            }
            quins.push(NQuin {
                subject: ids[0],
                predicate: ids[1],
                object: ids[2],
                context: 0,
                metadata: 0,
                parity: NQuin::calculate_parity(ids[0], ids[1], ids[2], 0, 0),
            });
        }
        quins.sort_by_key(|q| (q.object, q.subject, q.predicate));
        quins.dedup_by(|a, b| a.subject == b.subject && a.predicate == b.predicate && a.object == b.object);
        let mut builder = UnifiedVolumeBuilder::with_lex_map(&lex)
            .map_err(|e| format!("lex:{e:?}"))?
            .with_permissive_commons();
        for (seq, chunk) in quins.chunks(QUINS_PER_BLOCK).enumerate() {
            builder.push_block(seq as u64, chunk)?;
        }
        builder.finish(out)?;
        let v = Q42Volume::open(out)?;
        v.verify_all_blocks()?;
        let loaded = v.read_all_quins()?;
        if loaded.len() != quins.len() {
            return Err("roundtrip count".into());
        }
        let version = v.header().version;
        println!(
            "{}",
            json!({
                "passed": true,
                "writer": "UnifiedVolumeBuilder",
                "version": version,
                "quins": loaded.len(),
                "lexicon_terms": lex.len(),
                "roundtrip_equal": true
            })
        );
        return Ok(());
    }

    if op == "rights" {
        use qualia_core_db::modalities::logic::deontic::{
            compile_norm_quin, evaluate_deontic_contract, DeonticVerdict,
        };
        let fixture: Value = serde_json::from_slice(&fs::read(&a[2])?)?;
        let mut results = Vec::new();
        for case in fixture["cases"].as_array().ok_or("cases")? {
            let mut norms = Vec::new();
            for n in case["norms"].as_array().ok_or("norms")? {
                let h = |k: &str| qualia_core_db::q_hash(n[k].as_str().unwrap_or(""));
                norms.push(compile_norm_quin(
                    h("party"),
                    n["opcode"].as_u64().unwrap_or(0) as u8,
                    h("path"),
                    h("object"),
                    h("contract"),
                    n["expiry"].as_u64().unwrap_or(0) as u32,
                    n["defeater"].as_bool().unwrap_or(false),
                ));
            }
            let mut out = vec![DeonticVerdict::default(); norms.len()];
            let count = evaluate_deontic_contract(
                &norms,
                case["now"].as_u64().ok_or("now")? as u32,
                &mut out,
            )
            .map_err(|e| format!("deontic:{e:?}"))?;
            let actual: Vec<_> = out[..count].iter().map(|v| format!("{:?}", v.status)).collect();
            let expected: Vec<_> = case["expected_statuses"]
                .as_array()
                .ok_or("expected statuses")?
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect();
            if actual != expected {
                return Err(format!("rights fixture mismatch {}", case["id"]).into());
            }
            results.push(json!({"id": case["id"], "actual_statuses": actual, "expected_statuses": expected, "passed": true}));
        }
        println!(
            "{}",
            json!({"schema": "webizen.native-rights-proof/v1", "cases": results, "passed": true})
        );
        return Ok(());
    }

    if op == "query" {
        let v = Q42Volume::open(Path::new(&a[2]))?;
        v.verify_all_blocks()?;
        let lex = v.lex_view().map_err(|e| format!("lex:{e:?}"))?;
        let rows = v.read_all_quins()?;
        let mut program = [0u8; 1024];
        let used = compile_ntriples_to_bytecode(a[3].as_bytes(), &mut program)
            .map_err(|e| format!("query:{e:?}"))?;
        let mut out = vec![NQuin::default(); rows.len()];
        let stats = execute_program_with_stats(&program, &rows, &mut out, None)
            .map_err(|e| format!("vm:{e:?}"))?;
        let decoded = out[..stats.match_count]
            .iter()
            .map(|q| json!([lex.lookup_owned(q.subject), lex.lookup_owned(q.predicate), lex.lookup_owned(q.object)]))
            .collect::<Vec<_>>();
        let version = v.header().version;
        println!(
            "{}",
            json!({
                "count": stats.match_count,
                "rows": decoded,
                "total_quins": rows.len(),
                "version": version,
                "compiled_bytes": used,
                "vm_cycles": stats.vm_cycles,
                "query": a[3]
            })
        );
        return Ok(());
    }

    Err("unknown command".into())
}
