//! Answering an AI chat's asks from a phone or tablet (`docs/features/answer-chats.md`).
//! Claude Code asks the PC through a hook before it runs a command, changes a file or asks a
//! question; the hook is this PC's own listener, which waits for a device that was shown the
//! ask to answer. Silence never allows anything. `book` holds the asks and their rules, pure;
//! `claude` reads Claude Code's requests and writes its answers, pure; `listen` is the local
//! HTTP listener; `wire` turns the asks into the protocol's messages; `service` joins them;
//! `claude_settings` edits Claude Code's settings file, and only when switched on.

pub mod book;
pub mod claude;
pub mod claude_settings;
pub mod handle;
pub mod json_text;
pub mod listen;
pub mod opencode;
pub mod opencode_run;
pub mod opencode_switch;
pub mod service;
pub mod settings_file;
pub mod wire;

/// How long the hook waits for a device to answer. Past it, the PC asks on its own.
pub const ASK_TIME_MS: u64 = 60_000;
/// How long an ask that ended stays in the device's list.
pub const ENDED_KEPT_MS: u64 = 10_000;
