//! Interaction reticle, context prompt button, and keyboard shortcut help modal.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::{set_active_top_drawer, set_atlas_drawer_open};
use super::events_sky::emit_custom_event;
use super::hud_sync::sync_dynamic_hud;
use super::state::HUD_UI;
use super::tour_controls::handle_star_taxi_pad_button;

pub(super) fn set_help_modal_open(open: bool) {
    HUD_UI.with(|h| h.borrow_mut().help_open = open);
    if open {
        set_active_top_drawer(None, false);
        set_atlas_drawer_open(false);
        #[cfg(target_arch = "wasm32")]
        super::super::explorer_ui::close_drawer();
    }
    if let Some(modal) = doc().get_element_by_id("native-help-modal") {
        let _ = if open {
            modal.remove_attribute("hidden")
        } else {
            modal.set_attribute("hidden", "")
        };
    }
    if let Some(btn) = doc().get_element_by_id("native-help-toggle") {
        let _ = btn.set_attribute("aria-expanded", if open { "true" } else { "false" });
        let _ = btn.set_attribute("aria-pressed", if open { "true" } else { "false" });
    }
}

pub(super) fn toggle_help_modal() -> bool {
    let next = HUD_UI.with(|h| !h.borrow().help_open);
    set_help_modal_open(next);
    next
}

pub(super) fn install_interaction_and_help_hud(state: &Shared) -> Result<(), JsValue> {
    let reticle = element("native-reticle", "div")?;
    reticle.set_attribute("aria-hidden", "true")?;
    reticle.set_attribute("hidden", "")?;

    let prompt = element("native-context-prompt", "button")?;
    prompt.set_attribute("type", "button")?;
    prompt.set_attribute("hidden", "")?;
    prompt.set_attribute("aria-live", "polite")?;
    let s = state.clone();
    event(prompt.unchecked_ref(), "click", move |_| {
        let action = doc()
            .get_element_by_id("native-context-prompt")
            .and_then(|el| el.get_attribute("data-action-kind"))
            .unwrap_or_default();
        match action.as_str() {
            "drive" => {
                emit_custom_event(
                    "webizen:drive-toggle",
                    &json!({ "active": true, "source": "context-prompt" }),
                );
            }
            "board-taxi" => {
                handle_star_taxi_pad_button(&s);
            }
            "camp" => {
                emit_custom_event("webizen:hitch-toggle", &json!({ "source": "context-prompt" }));
            }
            _ => {
                if let Ok(mut w) = s.try_borrow_mut() {
                    let _ = super::super::play::interact_nearest(&mut w);
                }
            }
        }
        sync_dynamic_hud(&s);
    })?;

    let modal = element("native-help-modal", "aside")?;
    modal.set_attribute("role", "dialog")?;
    modal.set_attribute("aria-modal", "false")?;
    modal.set_attribute("aria-label", "Controls and keyboard shortcuts")?;
    modal.set_attribute("hidden", "")?;
    modal.set_inner_html(concat!(
        r#"<div class="help-head"><div><h2>Controls &amp; Interactions</h2><p>Seamless ground, creek, road, aero-orbital, and interplanetary controls</p></div><button type="button" id="native-help-close" class="native-pill">Close</button></div>"#,
        r#"<div class="help-grid">"#,
        r#"<section class="help-card"><h3>Explore &amp; Camera</h3><ul>"#,
        r#"<li><span>Modes</span><span><kbd>1</kbd> Observe <kbd>2</kbd> Walk <kbd>3</kbd> Fly</span></li>"#,
        r#"<li><span>Move &amp; Sprint</span><span><kbd>WASD</kbd> + <kbd>Shift</kbd></span></li>"#,
        r#"<li><span>Smooth Mouse Look</span><span><kbd>M</kbd> Lock / Right-Drag</span></li>"#,
        r#"<li><span>Pan Camera</span><span>Middle-Drag / <kbd>Shift</kbd>+Right-Drag</span></li>"#,
        r#"<li><span>1st / 3rd Perspective</span><span><kbd>V</kbd></span></li>"#,
        r#"<li><span>Hop / Crouch / Sit / Wave</span><span><kbd>Space</kbd> / <kbd>C</kbd> / <kbd>X</kbd> / <kbd>Z</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Road &amp; Solar Camp Rig</h3><ul>"#,
        r#"<li><span>Enter / Exit Wagon</span><span><kbd>F</kbd></span></li>"#,
        r#"<li><span>Hitch / Unhitch Camper</span><span><kbd>G</kbd> (or <kbd>H</kbd> driving)</span></li>"#,
        r#"<li><span>Deploy / Pack Solar Camp</span><span><kbd>K</kbd></span></li>"#,
        r#"<li><span>Headlights &amp; Chase Cam</span><span><kbd>L</kbd> / <kbd>C</kbd></span></li>"#,
        r#"<li><span>Handbrake / Recover</span><span><kbd>Space</kbd> / <kbd>Backspace</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Aero-Orbital &amp; Warp</h3><ul>"#,
        r#"<li><span>Convert Wagon &harr; Flight</span><span><kbd>T</kbd></span></li>"#,
        r#"<li><span>Climb / Descend</span><span><kbd>Space</kbd> / <kbd>Q</kbd> or <kbd>Ctrl</kbd></span></li>"#,
        r#"<li><span>Xenon Ion Thrusters</span><span>Auto &ge; 80 km</span></li>"#,
        r#"<li><span>Alcubierre Warp Bubble</span><span><kbd>B</kbd> (&ge; 2.5 km)</span></li>"#,
        r#"</ul></section>"#,
        r#"<section class="help-card"><h3>Ecology &amp; HUD</h3><ul>"#,
        r#"<li><span>Inspect Species / Station</span><span><kbd>E</kbd> or Click</span></li>"#,
        r#"<li><span>Rhizosphere Root X-Ray</span><span><kbd>R</kbd></span></li>"#,
        r#"<li><span>Clean View (Hide HUD)</span><span><kbd>U</kbd> (H is driving hitch)</span></li>"#,
        r#"<li><span>Live Telemetry / Stats</span><span><kbd>F3</kbd></span></li>"#,
        r#"<li><span>Close Drawer / Unlock</span><span><kbd>Esc</kbd></span></li>"#,
        r#"</ul></section>"#,
        r#"</div>"#
    ));
    if let Some(close_btn) = doc().get_element_by_id("native-help-close") {
        event(close_btn.unchecked_ref(), "click", move |_| {
            set_help_modal_open(false);
        })?;
    }
    Ok(())
}
