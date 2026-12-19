//! Host-owned macro registry, validation, and execution service.

pub mod registry;
pub mod service;

pub use registry::{MacroDefinition, MacroRegistry};
pub use service::{MacroService, MacroSettings};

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
