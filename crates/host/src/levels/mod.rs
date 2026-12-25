//! Level buttons on the PC: a wheel or a slider sets the PC's sound, the default
//! microphone, one program's sound, or the screen brightness, and a blind wheel
//! presses keys. The service keeps one tool running at a time, takes the newest
//! value, and reads a level only while somebody looks. Nothing here mutes a
//! sound, and nothing is changed that the person did not choose.

pub mod buttons;
pub mod few;
pub mod keys;
#[cfg(target_os = "linux")]
mod linux;
pub mod outputs;
pub mod platform;
pub mod pretend;
pub mod screen;
pub mod service;
pub mod tools;

pub use platform::{system_tools, tools_for};
pub use pretend::pretend_tools;

pub use buttons::LevelButtons;
pub use service::{LevelError, LevelService, LevelWatch, Offers};
pub use tools::{LevelTools, Stream};

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
