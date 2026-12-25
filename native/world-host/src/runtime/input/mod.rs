//! Interactive pointer, touch, wheel, pointer-lock, and keyboard input routing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

mod keyboard;
mod modality;
mod pointer;

pub(crate) use modality::{is_pointer_locked, toggle_pointer_lock};

pub(super) fn install_input(state: &Shared) -> Result<(), JsValue> {
    modality::set_active_input_modality(modality::detect_initial_input_modality());

    let canvas = state.borrow().canvas.clone();
    canvas.set_attribute("tabindex", "0")?;
    canvas.set_attribute(
        "aria-label",
        "Interactive native world. Press 1 Observe, 2 Walk, 3 Fly, F Drive, T Convert Flight, M Free-Look, E Inspect, ? Controls.",
    )?;
    canvas.set_attribute("style", "touch-action:none")?;

    pointer::install_pointer_handlers(state, canvas.unchecked_ref())?;
    keyboard::install_keyboard_handlers(state, canvas.unchecked_ref())?;

    Ok(())
}
