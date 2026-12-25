//! WASM Field Guide controller, biosphere proximity/soundscape poller, and focus navigation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::soundscape_wasm::modulate_bush_soundscape_wasm;
use super::card_renderer::render_field_guide_drawer_html;
use super::entry::{
    clean_species_display_name, merge_supplemental_riparian_entries, SpeciesCatalogEntry,
};
use super::guilds::is_non_fauna_kingdom;
use super::tour_atmosphere::{
    resolve_atmosphere_for_altitude, FieldGuideDiscovery, TimeOfDayPreset, DEFAULT_FAUNA_SPECIES,
    DEFAULT_FLORA_SPECIES,
};
use super::vocalization::{
    compute_species_framing_standoff_m, is_audio_opt_in_granted, vocalize_species_call_at,
};
use crate::runtime::instances::InstanceState64;
use crate::runtime::{doc, json, now, text, Shared, World};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

struct FieldGuideController {
    entries: Vec<SpeciesCatalogEntry>,
    placements: Vec<(String, String, InstanceState64, [f32; 3])>,
    discovery: FieldGuideDiscovery,
    kingdom_filter: Option<String>,
    time_of_day: TimeOfDayPreset,
    world: Option<Shared>,
    last_vocalize_ms: f64,
    last_inspected_slug: String,
    last_starfield: bool,
    poller_installed: bool,
}

impl Default for FieldGuideController {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            placements: Vec::new(),
            discovery: FieldGuideDiscovery::default(),
            kingdom_filter: None,
            time_of_day: TimeOfDayPreset::Midday,
            world: None,
            last_vocalize_ms: 0.0,
            last_inspected_slug: String::new(),
            last_starfield: false,
            poller_installed: false,
        }
    }
}

thread_local! {
    static FIELD_GUIDE: RefCell<FieldGuideController> =
        RefCell::new(FieldGuideController::default());
}

pub(super) fn set_controller_placements(
    entries: Vec<SpeciesCatalogEntry>,
    placements: Vec<(String, String, InstanceState64, [f32; 3])>,
) -> Vec<SpeciesCatalogEntry> {
    FIELD_GUIDE.with(|fg| {
        let mut st = fg.borrow_mut();
        for incoming in entries {
            if !st
                .entries
                .iter()
                .any(|e| e.slug.eq_ignore_ascii_case(&incoming.slug))
            {
                st.entries.push(incoming);
            }
        }
        merge_supplemental_riparian_entries(&mut st.entries);
        st.entries.sort_by(|a, b| a.slug.cmp(&b.slug));
        let total = st.entries.len();
        st.discovery.set_total_species(total);
        if !placements.is_empty() {
            st.placements = placements;
        }
        st.entries.clone()
    })
}

pub(crate) fn mark_species_discovered(slug: &str) -> bool {
    let newly = FIELD_GUIDE.with(|fg| fg.borrow_mut().discovery.mark_discovered(slug));
    if newly {
        sync_field_guide_ui();
        let (discovered, total) = FIELD_GUIDE.with(|fg| {
            let d = &fg.borrow().discovery;
            (d.discovered_count(), d.total_species)
        });
        crate::runtime::ui::emit_custom_event(
            "webizen:species-discovered",
            &json!({
                "slug": slug,
                "discovered": discovered,
                "total": total,
            }),
        );
    }
    newly
}

pub(crate) fn discovery_badge_text() -> String {
    FIELD_GUIDE.with(|fg| fg.borrow().discovery.badge_label())
}

pub fn hydrate_entries(entries: Vec<SpeciesCatalogEntry>) {
    if entries.is_empty() {
        return;
    }
    FIELD_GUIDE.with(|fg| {
        let mut ctrl = fg.borrow_mut();
        for incoming in entries {
            if let Some(existing) = ctrl
                .entries
                .iter_mut()
                .find(|e| e.slug.eq_ignore_ascii_case(&incoming.slug))
            {
                *existing = incoming;
            } else {
                ctrl.entries.push(incoming);
            }
        }
        merge_supplemental_riparian_entries(&mut ctrl.entries);
        ctrl.entries.sort_by(|a, b| a.slug.cmp(&b.slug));
        let total = ctrl.entries.len();
        ctrl.discovery.set_total_species(total);
    });
    sync_field_guide_ui();
}

pub(crate) fn species_count_loaded() -> usize {
    FIELD_GUIDE.with(|fg| fg.borrow().entries.len())
}

pub(crate) fn nearest_placement_for_slug(slug: &str) -> Option<[f32; 3]> {
    FIELD_GUIDE.with(|fg| {
        fg.borrow()
            .placements
            .iter()
            .find(|(s, ..)| s == slug)
            .map(|(_, _, _, pos)| *pos)
    })
}

pub(crate) fn current_time_of_day() -> TimeOfDayPreset {
    FIELD_GUIDE.with(|fg| fg.borrow().time_of_day)
}

pub(crate) fn set_current_time_of_day(preset: TimeOfDayPreset) {
    FIELD_GUIDE.with(|fg| {
        fg.borrow_mut().time_of_day = preset;
    });
}

pub(crate) fn set_field_guide_filter(kingdom: Option<&str>) {
    FIELD_GUIDE.with(|fg| {
        fg.borrow_mut().kingdom_filter = kingdom.map(str::to_string);
    });
    sync_field_guide_ui();
}

pub(crate) fn sync_field_guide_ui() {
    let (badge, dock_badge, html, filter_val, total_count, flora_count, fauna_count) =
        FIELD_GUIDE.with(|fg| {
            let st = fg.borrow();
            let (total_c, flora_c, fauna_c) = if st.entries.is_empty() {
                (
                    st.discovery.total_species,
                    DEFAULT_FLORA_SPECIES,
                    DEFAULT_FAUNA_SPECIES,
                )
            } else {
                let flora_c = st
                    .entries
                    .iter()
                    .filter(|e| is_non_fauna_kingdom(&e.kingdom))
                    .count();
                let fauna_c = st
                    .entries
                    .iter()
                    .filter(|e| e.kingdom.eq_ignore_ascii_case("fauna"))
                    .count();
                (st.entries.len(), flora_c, fauna_c)
            };
            (
                st.discovery.badge_label(),
                format!(
                    "Field Guide · {}/{}",
                    st.discovery.discovered_count(),
                    st.discovery.total_species
                ),
                render_field_guide_drawer_html(
                    &st.entries,
                    &st.discovery,
                    st.kingdom_filter.as_deref(),
                ),
                st.kingdom_filter.clone().unwrap_or_default(),
                total_c,
                flora_c,
                fauna_c,
            )
        });
    if let Some(btn) = doc().get_element_by_id("native-field-guide-toggle") {
        btn.set_text_content(Some(&dock_badge));
        let _ = btn.set_attribute("title", &badge);
    }
    if let Some(count) = doc().get_element_by_id("native-field-guide-count") {
        count.set_text_content(Some(&badge));
    }
    let all_label = format!("All ({total_count})");
    let flora_label = format!("Flora ({flora_count})");
    let fauna_label = format!("Fauna ({fauna_count})");
    for (id, key, label) in [
        ("native-fg-filter-all", "", all_label.as_str()),
        ("native-fg-filter-flora", "flora", flora_label.as_str()),
        ("native-fg-filter-fauna", "fauna", fauna_label.as_str()),
    ] {
        if let Some(tab) = doc().get_element_by_id(id) {
            tab.set_text_content(Some(label));
            let active = filter_val.eq_ignore_ascii_case(key);
            let _ = tab.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(list) = doc().get_element_by_id("native-field-guide-list") {
        list.set_inner_html(&html);
    }
}

pub(crate) fn focus_species_in_world(world: &mut World, slug: &str) -> bool {
    let info = FIELD_GUIDE.with(|fg| {
        let st = fg.borrow();
        let entry = st.entries.iter().find(|e| e.slug == slug).cloned()?;
        let pos = st
            .placements
            .iter()
            .find(|(s, ..)| s == slug)
            .map(|(_, _, _, p)| *p)
            .unwrap_or([-22.0, 4.5, 28.0]);
        Some((entry, pos))
    });
    let Some((entry, pos)) = info else {
        return false;
    };
    mark_species_discovered(slug);
    let is_sessile = is_non_fauna_kingdom(&entry.kingdom);
    let (_bound_r_m, standoff_m, target_agl_m) = compute_species_framing_standoff_m(&entry);
    let _ = crate::runtime::locomotion::set_mode(
        world,
        crate::runtime::locomotion::MovementMode::ObserveOrbit,
    );
    let ground = crate::runtime::locomotion::catchment_height_at(pos[0] as f64, pos[2] as f64) as f32;
    let target_y = pos[1].max(ground + target_agl_m);
    world.goal.target = [pos[0], target_y, pos[2]];
    world.goal.zoom = standoff_m;
    world.goal.pitch = 0.24;
    if world.reduced {
        world.camera = world.goal.clone();
        let _ = crate::runtime::set_camera(world);
    }
    let clean_common = clean_species_display_name(&entry.vernacular_name);
    let clean_sci = clean_species_display_name(&entry.scientific_name);
    if is_sessile && crate::runtime::locomotion::rhizosphere_xray_active() {
        text(
            "native-world-status",
            &format!(
                "{clean_common} ({clean_sci}) — Rhizosphere X-Ray active: inspecting roots & .emf exudates."
            ),
        );
    } else {
        text(
            "native-world-status",
            &format!(
                "Visiting {clean_common} ({clean_sci}) in {}.",
                entry.ecological_zone
            ),
        );
    }
    if is_audio_opt_in_granted() {
        if let Some(ref qac_url) = entry.call_qac_url {
            let yaw = world.goal.yaw;
            let horiz = world.goal.pitch.cos() * standoff_m;
            let listener_pos = [
                pos[0] + yaw.sin() * horiz,
                target_y + world.goal.pitch.sin() * standoff_m,
                pos[2] + yaw.cos() * horiz,
            ];
            let _ = vocalize_species_call_at(qac_url, [pos[0], target_y, pos[2]], listener_pos, yaw);
        }
    }
    true
}

fn trigger_nearest_fauna_vocalization(listener_pos: [f32; 3], listener_yaw: f32, now_ms: f64) {
    if !is_audio_opt_in_granted() {
        return;
    }
    let candidate = FIELD_GUIDE.with(|fg| {
        let mut st = fg.borrow_mut();
        if now_ms - st.last_vocalize_ms < 9_500.0 {
            return None;
        }
        let mut best: Option<(f32, [f32; 3], String, String)> = None;
        for (slug, _, _, pos) in &st.placements {
            let Some(entry) = st.entries.iter().find(|e| &e.slug == slug) else {
                continue;
            };
            let Some(ref qac) = entry.call_qac_url else {
                continue;
            };
            let dx = pos[0] - listener_pos[0];
            let dy = pos[1] - listener_pos[1];
            let dz = pos[2] - listener_pos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist <= 95.0 && best.as_ref().map(|(d, ..)| dist < *d).unwrap_or(true) {
                best = Some((dist, *pos, qac.clone(), slug.clone()));
            }
        }
        if best.is_some() {
            st.last_vocalize_ms = now_ms;
        }
        best
    });
    if let Some((_dist, caller_pos, qac_url, slug)) = candidate {
        let _ = vocalize_species_call_at(&qac_url, caller_pos, listener_pos, listener_yaw);
        mark_species_discovered(&slug);
    }
}

pub(super) fn install_biosphere_poller(world: Shared) {
    let already = FIELD_GUIDE.with(|fg| {
        let mut st = fg.borrow_mut();
        st.world = Some(world.clone());
        if st.poller_installed {
            true
        } else {
            st.poller_installed = true;
            false
        }
    });
    if already {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let cb = Closure::<dyn FnMut()>::new(move || {
        if doc().hidden() {
            return;
        }
        let Some(world_rc) = FIELD_GUIDE.with(|fg| fg.borrow().world.clone()) else {
            return;
        };
        let Ok(mut w) = world_rc.try_borrow_mut() else {
            return;
        };
        let cam_target = w.camera.target;
        let cam_yaw = w.camera.yaw;
        let cam_pitch = w.camera.pitch;
        let cam_zoom = w.camera.zoom;
        let horiz = cam_pitch.cos() * cam_zoom;
        let listener_pos = [
            cam_target[0] + cam_yaw.sin() * horiz,
            cam_target[1] + cam_pitch.sin() * cam_zoom,
            cam_target[2] + cam_yaw.cos() * horiz,
        ];
        let in_local_enu = crate::runtime::locomotion::current_regime()
            == crate::runtime::ocs_frames::ScaleRegime::LocalEnu;
        let alt_m = if !in_local_enu {
            w.receipt
                .get("locomotion")
                .and_then(|l| l.get("altitude_m"))
                .and_then(|v| v.as_f64())
                .unwrap_or(12_500_000.0)
        } else if crate::runtime::locomotion::current_mode()
            == crate::runtime::locomotion::MovementMode::ObserveOrbit
        {
            let ground = crate::runtime::locomotion::terrain_datum_at(
                listener_pos[0] as f64,
                listener_pos[2] as f64,
            );
            (listener_pos[1] as f64 - ground).max(0.0)
        } else {
            w.receipt
                .get("locomotion")
                .and_then(|l| l.get("altitude_m"))
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| (listener_pos[1] as f64).max(0.0))
        };
        let river_dist_m = if in_local_enu {
            let rx = crate::runtime::locomotion::catchment_river_x(listener_pos[2] as f64);
            (listener_pos[0] as f64 - rx).abs()
        } else {
            1_000_000.0
        };
        modulate_bush_soundscape_wasm(in_local_enu, alt_m, river_dist_m);

        let inspected_slug = w
            .receipt
            .get("inspected_species")
            .and_then(|s| s.get("slug"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if !inspected_slug.is_empty() {
            let changed = FIELD_GUIDE.with(|fg| {
                let mut st = fg.borrow_mut();
                if st.last_inspected_slug != inspected_slug {
                    st.last_inspected_slug = inspected_slug.clone();
                    true
                } else {
                    false
                }
            });
            if changed {
                mark_species_discovered(&inspected_slug);
            }
        }

        if in_local_enu && alt_m < 45.0 {
            let nearby: Vec<String> = FIELD_GUIDE.with(|fg| {
                let st = fg.borrow();
                let mut found = Vec::new();
                for (slug, _, _, pos) in &st.placements {
                    if st.discovery.is_discovered(slug) {
                        continue;
                    }
                    let dx = pos[0] - cam_target[0];
                    let dz = pos[2] - cam_target[2];
                    if (dx * dx + dz * dz).sqrt() <= 14.0 {
                        found.push(slug.clone());
                    }
                }
                found
            });
            for slug in nearby {
                mark_species_discovered(&slug);
            }
        }

        let preset = current_time_of_day();
        let resolved = resolve_atmosphere_for_altitude(preset, alt_m);
        let star_changed = FIELD_GUIDE.with(|fg| {
            let mut st = fg.borrow_mut();
            if st.last_starfield != resolved.starfield_active {
                st.last_starfield = resolved.starfield_active;
                true
            } else {
                false
            }
        });
        if star_changed {
            crate::runtime::ui::apply_atmosphere_spec(&mut w, resolved);
        }

        crate::runtime::ui::refresh_streaming_status_pill(&w);
        drop(w);
        if in_local_enu && alt_m < 180.0 {
            trigger_nearest_fauna_vocalization(listener_pos, cam_yaw, now());
        }
    });
    let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
        cb.as_ref().unchecked_ref(),
        1200,
    );
    cb.forget();
}
