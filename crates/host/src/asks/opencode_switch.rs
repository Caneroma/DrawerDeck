//! OpenCode's asks switch, for the host and for the PC window: the setting in the config file and
//! the service's asks move together, and the window reads whether the switch is on and whether the
//! program is on this PC. A dev host reads nothing of this PC, so its switch is off and cannot be
//! turned on.

use std::path::{Path, PathBuf};

use crate::asks::service::AskService;
use crate::chats::source::Locations;

/// The switch of OpenCode's asks, as the host and the window handle it. Cheap to clone.
#[derive(Clone)]
pub struct OpenCodeSwitch {
    service: AskService,
    config_file: PathBuf,
    /// This PC's folder of the program; None for a dev host, which reads nothing of this PC.
    locations: Option<Locations>,
}

/// Binds OpenCode's folder of this PC and sets the switch as the config file has it. A dev host
/// (`dev`) binds nothing and stays off. Needs the runtime: the bell runs on it.
pub fn start_opencode_switch(
    service: &AskService,
    config_file: &Path,
    dev: bool,
    configured: bool,
) -> OpenCodeSwitch {
    let locations = (!dev).then(Locations::system);
    open_switch(service, config_file, locations, configured && !dev)
}

/// The same with the folder of this PC given, so that a test can give its own.
pub(crate) fn open_switch(
    service: &AskService,
    config_file: &Path,
    locations: Option<Locations>,
    configured: bool,
) -> OpenCodeSwitch {
    if let Some(locations) = &locations {
        service.bind_opencode(locations.clone());
    }
    service.set_opencode(configured && locations.is_some());
    OpenCodeSwitch {
        service: service.clone(),
        config_file: config_file.to_path_buf(),
        locations,
    }
}

impl OpenCodeSwitch {
    /// Whether the asks of OpenCode are on.
    pub fn is_on(&self) -> bool {
        self.service.opencode_on()
    }

    /// Whether the `opencode` command is on this PC.
    pub fn command_found(&self) -> bool {
        self.locations
            .as_ref()
            .and_then(|locations| locations.find_command("opencode"))
            .is_some()
    }

    /// Switches the asks on or off. The config file is written first: when that fails, nothing
    /// changes and the error says so. A dev host cannot be switched.
    pub fn set(&self, on: bool) -> Result<(), String> {
        if self.locations.is_none() {
            return Err("OpenCode's asks are not read in development mode.".to_string());
        }
        crate::config::set_asks_opencode(&self.config_file, on)
            .map_err(|_| "The setting could not be saved.".to_string())?;
        self.service.set_opencode(on);
        Ok(())
    }
}

#[cfg(test)]
#[path = "opencode_switch_tests.rs"]
mod tests;
