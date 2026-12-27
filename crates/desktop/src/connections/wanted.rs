//! What a device asked for when it opened the Connections place on the PC (`ShowOnPc`):
//! the AI program that waits, and the device whose "Can answer" is framed. The window
//! takes it once, when it shows the section, and then clears it.

/// The program to open at, one of `CHAT_PROGRAMS` ("Claude Code" or "OpenCode"), and the
/// id of the device that asked, when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub program: &'static str,
    pub device: Option<String>,
}
