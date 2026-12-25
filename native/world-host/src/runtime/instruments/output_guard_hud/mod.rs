//! Output Guard HUD: `OUT-01..06` Output Adaptation Inspector, `OUT-05` ITU-R BT.1702
//! Harding `< 3.0 Hz` Safe-Strobe Stress Test, and `OUT-06` Morton Z-Order 2D Atlas Explorer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod harding_sim;
mod inspector;
mod morton_view;

use super::*;
use harding_sim::run_harding_stress_test;
use inspector::{read_active_host_snapshot, render_output_inspector, MODE_SPECS, STIMULI};
use morton_view::render_morton_explorer;

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc()
        .get_element_by_id("native-lab-output")
        .ok_or(err("Missing output guard instrument"))?;
    add(&root, "h3", "", "OUT-01..06 Output Adaptation Inspector")?;
    add(
        &root,
        "p",
        "",
        "Compare each Etalon output adaptation mode against your active Anvil host profile, run the real OUT-05 ITU-R BT.1702 Harding < 3.0 Hz flash guard across 24 frames, and inspect OUT-06 Morton Z-order atlas packing.",
    )?;

    add(&root, "label", "", "Output adaptation mode")?.set_attribute("for", "native-output-mode")?;
    let mode_sel = add(&root, "select", "native-output-mode", "")?;
    for m in &MODE_SPECS {
        option(&mode_sel, m.code, m.label)?;
    }
    let sync_btn = button(&root, "native-output-sync", "Refresh active GPU profile")?;
    add(&root, "div", "native-output-inspector", "")?;

    for (target, ev) in [(mode_sel, "change"), (sync_btn, "click")] {
        let st = state.clone();
        event(target.unchecked_ref(), ev, move |_| {
            if let Err(e) = render_output_inspector(&st) {
                error(e);
            }
        })?;
    }
    if let Some(tab_btn) = doc().get_element_by_id("native-lab-tab-output") {
        let st = state.clone();
        event(tab_btn.unchecked_ref(), "click", move |_| {
            let _ = render_output_inspector(&st);
        })?;
    }

    add(
        &root,
        "h3",
        "",
        "OUT-05 Harding < 3.0 Hz Safe-Strobe Stress Test",
    )?;
    add(&root, "label", "", "Flash stimulus (24 frames @ 24 fps)")?
        .set_attribute("for", "native-output-harding-stimulus")?;
    let stim_sel = add(&root, "select", "native-output-harding-stimulus", "")?;
    for &(_, id, label) in &STIMULI {
        option(&stim_sel, id, label)?;
    }
    let run_btn = button(
        &root,
        "native-output-harding-run",
        "Run Real Harding Guard Simulation",
    )?;
    add(&root, "div", "native-output-harding-summary", "")?;
    let st = state.clone();
    event(run_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = run_harding_stress_test(&st) {
            error(e);
        }
    })?;

    add(&root, "h3", "", "OUT-06 Morton Z-Order 2D Atlas Explorer")?;
    add(&root, "label", "", "Atlas grid side")?
        .set_attribute("for", "native-output-morton-side")?;
    let side_sel = add(&root, "select", "native-output-morton-side", "")?;
    option(&side_sel, "2", "4x4 (16 tiles, 512x512 px)")?;
    option(&side_sel, "3", "8x8 (64 tiles, 256x256 px)")?;

    let tile_in = input(
        &root,
        "native-output-morton-tile",
        "Morton tile index (0..15)",
        "number",
        "5",
    )?;
    tile_in.set_min("0");
    tile_in.set_max("15");
    tile_in.set_step("1");
    add(&root, "div", "native-output-morton-view", "")?;

    event(side_sel.unchecked_ref(), "change", move |_| {
        if let Err(e) = render_morton_explorer(true) {
            error(e);
        }
    })?;
    event(tile_in.unchecked_ref(), "input", move |_| {
        if let Err(e) = render_morton_explorer(false) {
            error(e);
        }
    })?;
    render_output_inspector(state)?;
    render_morton_explorer(false)?;
    if !read_active_host_snapshot(state).from_live_receipt {
        if let Some(win) = web_sys::window() {
            let st = state.clone();
            let cb = Closure::once(move || {
                if !doc().hidden() {
                    let _ = render_output_inspector(&st);
                }
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                300,
            );
            cb.forget();
        }
    }
    Ok(())
}
