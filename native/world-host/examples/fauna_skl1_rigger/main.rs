// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native QualiaDB SKL1 Fauna Skeletal Rigger for Cotter Drive wildlife `.10d` assets.
//!
//! Uses `qualia_core_db::container_10d::skeletal_section::encode_skeletal_section_into`,
//! `skeletal_container::attach_skeletal_section_into`, and verifies every sealed `.10d`
//! through `SkeletalSection::parse` and `SkeletalPlayer::from_section_with_budget`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod birds;
mod explorer;
mod fauna_small;
mod macropod;
mod rig_math;

use std::fs;
use std::path::Path;

use birds::{rig_fairywren, rig_ground_forager, rig_kookaburra};
use explorer::rig_explorer_human;
use fauna_small::{rig_platypus, rig_wombat};
use macropod::rig_macropod;

fn main() {
    let synth = Path::new("../../../synth/production");
    let out = Path::new("../../artifacts/skl1-rigged");
    fs::create_dir_all(out).expect("mkdir skl1-rigged");

    let roo_src = synth.join(r"cotter-v2-lod1-macropus\macropus-giganteus-v2-lod1.10d");
    rig_macropod(
        &roo_src,
        &out.join("macropus-giganteus-v2-skl1-graze.10d"),
        1.0,
        "roo_graze_root",
    );
    rig_macropod(
        &roo_src,
        &out.join("macropus-giganteus-v2-skl1-bound.10d"),
        1.0,
        "roo_bound_root",
    );

    let wallaby_src = synth.join(r"cotter-v2-lod1-wallabia\wallabia-bicolor-v2-lod1.10d");
    rig_macropod(
        &wallaby_src,
        &out.join("wallabia-bicolor-v2-skl1.10d"),
        0.56,
        "wallaby_root",
    );

    let wombat_src = synth.join(r"cotter-v2-lod1-vombatus\vombatus-ursinus-v2-lod1.10d");
    rig_wombat(&wombat_src, &out.join("vombatus-ursinus-v2-skl1.10d"));

    let kooka_src = synth.join(r"cotter-v2-lod1-dacelo\dacelo-novaeguineae-flight-v2-lod1.10d");
    rig_kookaburra(
        &kooka_src,
        &out.join("dacelo-novaeguineae-flight-v2-skl1.10d"),
    );

    let cockatoo_src = synth.join(r"cotter-v2-cacatua-flight\cacatua-galerita-flight-v2.10d");
    rig_kookaburra(
        &cockatoo_src,
        &out.join("cacatua-galerita-flight-v2-skl1.10d"),
    );

    let magpie_src = synth.join(r"cotter-v2-gymnorhina\gymnorhina-tibicen-v2.10d");
    rig_ground_forager(
        &magpie_src,
        &out.join("gymnorhina-tibicen-v2-skl1.10d"),
        1.0,
        "magpie_root",
    );

    let raven_src = synth.join(r"cotter-v2-corvus\corvus-coronoides-v2.10d");
    rig_ground_forager(
        &raven_src,
        &out.join("corvus-coronoides-v2-skl1.10d"),
        1.22,
        "raven_root",
    );

    let wren_m_src = synth.join(r"cotter-v2-malurus-male\malurus-cyaneus-male-v2.10d");
    rig_fairywren(
        &wren_m_src,
        &out.join("malurus-cyaneus-male-v2-skl1.10d"),
        "wren_male_root",
    );

    let wren_f_src = synth.join(r"cotter-v2-malurus-female\malurus-cyaneus-female-v2.10d");
    rig_fairywren(
        &wren_f_src,
        &out.join("malurus-cyaneus-female-v2-skl1.10d"),
        "wren_female_root",
    );

    let platy_src =
        synth.join(r"cotter-v2-lod1-ornithorhynchus\ornithorhynchus-anatinus-v2-lod1.10d");
    rig_platypus(&platy_src, &out.join("ornithorhynchus-anatinus-v2-skl1.10d"));

    let male_src = synth.join(r"webizen-explorer-male-v4b\explorer-male-v3.10d");
    rig_explorer_human(
        &male_src,
        &out.join("explorer-male-v3-skl1.10d"),
        false,
        "explorer_male_root",
    );

    let female_src = synth.join(r"webizen-explorer-female-v3d\explorer-female-v3.10d");
    rig_explorer_human(
        &female_src,
        &out.join("explorer-female-v3-skl1.10d"),
        true,
        "explorer_female_root",
    );

    println!("ALL 13 SKL1 SKELETAL RIGS (11 WILDLIFE + 2 PLAYABLE EXPLORERS) SEALED AND VERIFIED!");
}
