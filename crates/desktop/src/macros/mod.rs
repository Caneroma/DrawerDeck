//! Macro editor model: form state, validation, key capture and presets. The
//! editor window draws on these; nothing here depends on egui drawing. Until
//! the window uses every item, the non-test build leaves some unused.
#![cfg_attr(not(test), allow(dead_code))]

pub mod hotkey;
pub mod model;
pub mod presets;
pub mod script_form;
pub mod script_presets;
