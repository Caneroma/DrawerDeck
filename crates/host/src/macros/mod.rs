//! Host-owned macro registry, validation, and execution service.

pub mod actions;
mod icon_files;
mod icon_html;
pub mod icons;
pub mod registry;
pub mod script;
pub mod service;
pub mod starter;
mod store;
mod writer;

pub use actions::{MacroActions, SystemMacroActions};
pub use registry::{MacroDefinition, MacroKind, MacroRegistry};
pub use script::{Interpreter, available_interpreters};
pub use service::{MacroService, MacroSettings};
pub use store::MacroStore;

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
    #[error("internal error: {0}")]
    Internal(String),
}
