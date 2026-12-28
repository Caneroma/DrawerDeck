//! AI chats on this PC: which chat program is working, asks you, is done, stopped
//! or failed. A device gets the program, the title, the state and since when, and
//! nothing else: no text of the chat, no folder, no question and no id of the
//! program. The programs are read only while a device watches with the chats right.

pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod opencode;
pub mod pretend;
pub mod run;
pub mod service;
pub mod source;
pub mod title;
pub mod tracker;

pub use service::{ChatService, ChatWatch};
pub use source::{ChatSource, Locations, Seen};
pub use tracker::ChatView;

#[cfg(test)]
#[path = "privacy_tests.rs"]
mod privacy_tests;
