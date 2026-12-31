//! Host-owned macro registry, validation, and execution service.

pub mod actions;
pub mod deck_file;
mod ending;
pub mod few;
pub mod fixed_look;
pub mod icon;
mod icon_files;
mod icon_html;
pub mod icons;
pub mod info;
pub mod keys_to;
pub mod level;
pub mod logo_refresh;
#[cfg(test)]
mod mic_level_tests;
#[cfg(test)]
mod music_limits_tests;
pub mod open;
pub mod places;
pub mod probes;
pub mod program_keys;
mod program_mic;
pub mod registry;
#[cfg(test)]
mod run_fault_tests;
pub mod script;
pub(crate) mod script_run;
pub mod service;
pub mod starter;
mod state;
pub mod steps;
#[cfg(test)]
mod steps_run_tests;
#[cfg(test)]
mod steps_tests;
mod store;
pub mod switch;
pub mod talk;
pub mod tiles;
#[cfg(test)]
mod timer_tests;
mod writer;

pub use actions::{MacroActions, SystemMacroActions};
pub use keys_to::KeysTo;
pub use program_mic::OfMic;
pub use registry::{MacroDefinition, MacroKind, MacroRegistry};
pub use script::{Interpreter, available_interpreters};
pub use service::{MacroService, MacroSettings};
pub use state::StateProbes;
pub use store::MacroStore;
pub use switch::{Switch, When};
pub use talk::TalkHold;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MacroError {
    #[error("invalid macros configuration: {0}")]
    InvalidConfig(String),
    #[error("macro not found: {0}")]
    NotFound(String),
    #[error("macro requires confirmation")]
    ConfirmRequired,
    #[error("macro is busy")]
    Busy,
    /// A step of a button of several steps cannot work now; nothing has run.
    #[error("not ready: {0}")]
    NotReady(String),
    /// A step asked for does not exist in the button.
    #[error("invalid step: {0}")]
    InvalidStep(String),
    /// The button is not allowed yet (a deck added from a file): nothing of it runs.
    #[error("not allowed yet")]
    NotAllowed,
    #[error("internal error: {0}")]
    Internal(String),
}
