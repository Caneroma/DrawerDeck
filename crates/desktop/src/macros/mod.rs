//! Macro editor: the Macros section of the window. The model (form state,
//! validation, presets, key capture, script rules) has no egui types; the
//! other files draw it and call the host's `MacroStore` for every change.
pub mod editor_state;
pub mod fields;
pub mod form;
pub mod hotkey;
pub mod icon_backfill;
pub mod icon_job;
pub mod icon_row;
pub mod keys_view;
pub mod layout;
pub mod list;
pub mod model;
pub mod ops;
pub mod presets;
pub mod preview;
pub mod script_form;
pub mod script_presets;
pub mod script_view;
pub mod site_icon;
pub mod view;
