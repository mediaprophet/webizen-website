// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::super::knowledge::QuinIndex;
use super::super::locomotion::{terrain_height_at, catchment_river_x};
use super::actuation::ActuationState;
use super::rdf_spec::extract_all_artefact_specs;
use super::skid_rack::{solve_skid_rack_bay_bus, BayModuleInput};
use super::types::{
    ArtefactPhysicsSpec, CollisionResponse, MountKind, SubstrateKind, WaterRelation,
    COTTER_RIVER_WATERLINE_Y_M, DEFAULT_VEHICLE_MASS_KG, ISO_SKID_BAY_COUNT, ISO_SKID_BAY_PITCH_M,
};
use super::water_field::{WaterBasin, ZoneWaterField};
use super::world::HmcPhysicsWorld;

pub(super) struct LiveHmcPhysicsRuntime {
    pub(super) world: HmcPhysicsWorld,
    pub(super) last_walker_pos: [f64; 3],
    pub(super) has_walker_sample: bool,
    pub(super) last_time_s: Option<f64>,
}

impl LiveHmcPhysicsRuntime {
    pub(super) fn seeded_default() -> Self {
        let mut water = ZoneWaterField::new();
        let rx0 = catchment_river_x(6.0);
        // Register an explicit moored-channel basin for the default pontoon until DEM hydrology loads.
        water.register_basin(WaterBasin {
            id: "default-pontoon-channel".into(),
            center_xz: [rx0, 6.0],
            half_extents_xz: [6.0, 12.0],
            yaw_rad: 0.0,
            waterline_y: COTTER_RIVER_WATERLINE_Y_M,
            max_depth_m: 1.4,
            flow_xz: [0.0, 0.42],
            wave_amp_m: 0.035,
        });
        let mut world = HmcPhysicsWorld::with_water(water);

        // Seed canonical QuinIndex specs so dual CURIE/IRI extraction, STEM rules, and enum
        // descriptors execute genuinely on live runtime startup.
        let mut seed_map = std::collections::BTreeMap::new();
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "rdf:type".to_string()),
            vec!["made:Artefact".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:substrate".to_string()),
            vec![format!("\"{}\"", SubstrateKind::WaterSurface.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:waterRelation".to_string()),
            vec![format!("\"{}\"", WaterRelation::Afloat.as_str())],
        );
        seed_map.insert(
            (
                "urn:qualia:design:river-pontoon:rev1".to_string(),
                "made:collisionResponse".to_string(),
            ),
            vec![format!("\"{}\"", CollisionResponse::YieldThenStop.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:mount".to_string()),
            vec![format!("\"{}\"", MountKind::Fixed.as_str())],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:lengthM".to_string()),
            vec!["\"4.70\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:widthM".to_string()),
            vec!["\"2.10\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:heightM".to_string()),
            vec!["\"1.15\"".to_string()],
        );
        seed_map.insert(
            ("urn:qualia:design:river-pontoon:rev1".to_string(), "made:curbMassKg".to_string()),
            vec!["\"480.0\"".to_string()],
        );
        let seed_index = QuinIndex {
            index: seed_map,
            rows: 9,
        };
        for mut spec in extract_all_artefact_specs(&seed_index) {
            if spec.mount == Some(MountKind::Fixed) {
                let _rule = MountKind::Fixed.placement_rule();
            }
            let act = ActuationState {
                modal_freq_hz: 2.2,
                active_clip: "bob_wave".to_string(),
                available_clips: vec!["bob_wave".to_string()],
                primary_actuation_rad: 0.25 * 0.85,
                secondary_actuation_rad: 0.15 * 0.45,
                surface_weathering_factor: 0.05,
                bus_power_active: true,
                collision_response: "yield_then_stop".to_string(),
                ..ActuationState::default()
            };
            spec.animation_clips = act.available_clips.clone();
            world.register_instance(
                "river-pontoon",
                "river-pontoon",
                spec,
                [rx0, COTTER_RIVER_WATERLINE_Y_M, 6.0],
                0.0,
                [1.0, 1.0, 1.0],
            );
            if let Some(b) = world.bodies.last_mut() {
                b.actuation = Some(act);
            }
        }

        // Seed Community Grounds terrace OBB building colliders at CG_TERRACE_ANCHOR (52.0, 148.0).
        let cg_buildings = [
            (
                "cg-field-studio",
                "community-field-studio",
                [52.0, terrain_height_at(52.0, 148.0), 148.0],
                0.0,
                [8.4, 3.2, 5.4],
            ),
            (
                "cg-ablution-block",
                "community-ablution-block",
                [64.0, terrain_height_at(64.0, 148.0), 148.0],
                0.0,
                [6.0, 2.8, 3.2],
            ),
            (
                "cg-natural-pool",
                "natural-pool",
                [42.0, terrain_height_at(42.0, 156.0), 156.0],
                0.0,
                [5.2, 1.1, 3.16],
            ),
        ];
        for (inst_id, slug, pos, yaw, dims) in cg_buildings {
            let spec = ArtefactPhysicsSpec {
                subject: format!("urn:qualia:design:{slug}:rev1"),
                slug: slug.to_string(),
                label: slug.replace('-', " "),
                length_m: Some(dims[0]),
                height_m: Some(dims[1]),
                width_m: Some(dims[2]),
                curb_mass_kg: Some(12_500.0),
                substrate: Some(SubstrateKind::EngineeredPad),
                water_relation: Some(WaterRelation::AboveGrade),
                collision_response: Some(CollisionResponse::StaticStop),
                mount: Some(MountKind::Fixed),
                ..ArtefactPhysicsSpec::default()
            };
            world.register_instance(inst_id, slug, spec, pos, yaw, [1.0, 1.0, 1.0]);
        }

        // Seed 6-bay ISO-20ft microgrid skid rack & solve BayBus net thermal balance.
        let rack_pos = [58.0, terrain_height_at(58.0, 138.0), 138.0];
        let rack_spec = ArtefactPhysicsSpec {
            subject: "urn:qualia:design:skid-iso-20:rev1".into(),
            slug: "skid-iso-20".into(),
            label: "ISO-20ft 6-Bay Microgrid Skid".into(),
            length_m: Some(6.06),
            width_m: Some(2.44),
            height_m: Some(2.59),
            curb_mass_kg: Some(DEFAULT_VEHICLE_MASS_KG * 1.4),
            substrate: Some(SubstrateKind::CompactedGrade),
            water_relation: Some(WaterRelation::AboveGrade),
            collision_response: Some(CollisionResponse::StaticStop),
            mount: Some(MountKind::IsoSkid),
            bay_count: Some(ISO_SKID_BAY_COUNT),
            bay_pitch_m: Some(ISO_SKID_BAY_PITCH_M),
            ..ArtefactPhysicsSpec::default()
        };
        world.register_instance(
            "cg-iso-skid-0",
            "skid-iso-20",
            rack_spec,
            rack_pos,
            0.0,
            [1.0, 1.0, 1.0],
        );
        if let Ok(assembly) = solve_skid_rack_bay_bus(
            "cg-iso-skid-0",
            rack_pos,
            0.0,
            &[
                BayModuleInput {
                    id: "skid-mod-compute".into(),
                    bay_index: 0,
                    bay_span: 2,
                    thermal_export_kw: 12.0,
                },
                BayModuleInput {
                    id: "skid-mod-battery".into(),
                    bay_index: 2,
                    bay_span: 2,
                    thermal_export_kw: -2.4,
                },
                BayModuleInput {
                    id: "skid-mod-wash".into(),
                    bay_index: 4,
                    bay_span: 2,
                    thermal_export_kw: -6.0,
                },
            ],
        ) {
            world.racks.push(assembly);
        }

        // Seed representative riparian RootedSway trees matching real scene flora assets & placements:
        // `"eucalyptus-camaldulensis"`, `"casuarina-cunninghamiana"` (`"cotter-cg-she-oak-01..04"`), and `"acacia-dealbata"`.
        let riparian_trees: [(&str, &str, &str, [f64; 2], f64, f64); 8] = [
            ("cotter-cg-she-oak-01", "casuarina-cunninghamiana", "River She-Oak", [10.5, 9.5], 0.25, 420.0),
            ("cotter-cg-she-oak-02", "casuarina-cunninghamiana", "River She-Oak", [1.5, 12.5], 1.90, 440.0),
            ("cotter-cg-she-oak-03", "casuarina-cunninghamiana", "River She-Oak", [-7.5, 11.0], 3.40, 400.0),
            ("cotter-cg-she-oak-04", "casuarina-cunninghamiana", "River She-Oak", [14.0, 2.0], 4.80, 430.0),
            ("eucalyptus-camaldulensis-0", "eucalyptus-camaldulensis", "River Red Gum", [rx0 + 9.5, 4.0], 0.40, 860.0),
            ("eucalyptus-camaldulensis-1", "eucalyptus-camaldulensis", "River Red Gum", [rx0 - 9.5, 10.0], 1.25, 910.0),
            ("acacia-dealbata-0", "acacia-dealbata", "Silver Wattle", [rx0 + 14.0, 16.0], 0.85, 210.0),
            ("acacia-dealbata-1", "acacia-dealbata", "Silver Wattle", [46.0, 142.0], 2.15, 225.0),
        ];
        for (inst_id, slug, label, [tx, tz], yaw, mass_kg) in riparian_trees {
            let tree_spec = ArtefactPhysicsSpec {
                subject: format!("urn:qualia:taxon:{slug}:{inst_id}"),
                slug: slug.to_string(),
                label: label.to_string(),
                is_darwinian_taxon: true,
                length_m: Some(2.4),
                width_m: Some(2.4),
                height_m: Some(11.5),
                curb_mass_kg: Some(mass_kg),
                substrate: Some(SubstrateKind::SoilRooted),
                water_relation: Some(WaterRelation::AboveGrade),
                collision_response: Some(CollisionResponse::RootedSway),
                mount: Some(MountKind::Fixed),
                ..ArtefactPhysicsSpec::default()
            };
            world.register_instance(
                inst_id,
                slug,
                tree_spec,
                [tx, terrain_height_at(tx, tz), tz],
                yaw,
                [1.0, 1.0, 1.0],
            );
        }

        Self {
            world,
            last_walker_pos: [0.0, 0.0, 0.0],
            has_walker_sample: false,
            last_time_s: None,
        }
    }
}
