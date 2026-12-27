//! The reader for calendar files (`docs/features/connections.md`, Google Calendar's
//! private address). Text in, meetings out: no network, no file, no alert here. The
//! file is read as far as it goes: a file that is cut, doubled or mixed up gives what
//! is right in it and never a panic; a limit that is reached stops the reading.
//!
//! `lines` splits the text into properties, `civil` does the dates, `zone` says what
//! a time is in its zone, `repeat` gives the dates of a repeated meeting, and `read`
//! puts it together into `next_meetings`.

pub mod address;
pub mod alerts;
pub mod civil;
pub mod fetch;
pub mod lines;
pub mod read;
pub mod repeat;
pub mod service;
pub mod state;
#[cfg(test)]
pub mod test_server;
pub mod zone;
