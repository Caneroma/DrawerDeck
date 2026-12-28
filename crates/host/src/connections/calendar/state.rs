//! What the calendar's state is for the window, in one sentence each. The sentences hold
//! no address: the address is a password and is never shown or printed.

/// Where the calendar stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// No address is kept.
    NoAddress,
    /// An address is kept and the calendar is not read yet.
    Waiting,
    /// The calendar was read: how many meetings are still ahead in the reading.
    Connected { next: usize },
    /// The address does not open a calendar.
    WrongAddress,
    /// No connection, or the server does not answer.
    NoInternet,
    /// Google asks to wait.
    TooOften,
    /// Something else went wrong.
    Failed,
}

/// The line the window adds when a meeting's time zone is one nobody knows.
pub const UNKNOWN_ZONE: &str = "Some meetings have an unknown time zone. Their time may be off.";

/// The sentence the window shows for a state.
pub fn sentence(status: &Status) -> String {
    match status {
        Status::NoAddress => "No address yet. Paste the secret address of your calendar.".to_string(),
        Status::Waiting => "Connected, reading the calendar.".to_string(),
        Status::Connected { next: 0 } => "Connected, no meeting in the next two days.".to_string(),
        Status::Connected { next: 1 } => "Connected, 1 meeting next.".to_string(),
        Status::Connected { next } => format!("Connected, {next} meetings next."),
        Status::WrongAddress => {
            "This address does not open a calendar. Copy the secret address again from Google Calendar.".to_string()
        }
        Status::NoInternet => "No internet now. DrawerDeck tries again in 10 minutes; the last meetings stay.".to_string(),
        Status::TooOften => "Google asks to wait a while. DrawerDeck tries again later; the last meetings stay.".to_string(),
        Status::Failed => "The calendar could not be read. DrawerDeck tries again in 10 minutes.".to_string(),
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
