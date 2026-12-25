//! Power actions (power off, suspend, restart, lock) executed through a backend.
//!
//! The host only asks the operating system politely: Linux calls logind over the
//! system D-Bus, Windows calls the shutdown, suspend and lock APIs. `--dev` uses a
//! refusing backend so the dev host and tests never power anything off, and tests
//! use a fake backend. Backend failures are fixed plain messages and never echo
//! system output.

use std::sync::{Arc, Mutex, PoisonError};

use thiserror::Error;

/// A power action requested by a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    PowerOff,
    Suspend,
    Restart,
    Lock,
}

impl PowerAction {
    /// Map the wire enum value. Unspecified and unknown values are invalid.
    pub fn from_proto(action: i32) -> Option<Self> {
        match deck_protocol::PowerAction::try_from(action).ok()? {
            deck_protocol::PowerAction::PowerOff => Some(Self::PowerOff),
            deck_protocol::PowerAction::Suspend => Some(Self::Suspend),
            deck_protocol::PowerAction::Restart => Some(Self::Restart),
            deck_protocol::PowerAction::Lock => Some(Self::Lock),
            deck_protocol::PowerAction::Unspecified => None,
        }
    }

    /// The wire enum value for this action.
    pub fn to_proto(self) -> i32 {
        let action = match self {
            Self::PowerOff => deck_protocol::PowerAction::PowerOff,
            Self::Suspend => deck_protocol::PowerAction::Suspend,
            Self::Restart => deck_protocol::PowerAction::Restart,
            Self::Lock => deck_protocol::PowerAction::Lock,
        };
        action as i32
    }
}

/// Fixed plain failures. The display text is short and never contains system output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PowerError {
    /// `--dev` mode refuses every power action.
    #[error("Power controls are off in development mode.")]
    DevRefused,
    /// The system refused permission for the action.
    #[error("The system did not allow this power action.")]
    Denied,
    /// No usable power backend or system service is reachable.
    #[error("Power controls are not available right now.")]
    Unavailable,
    /// The operating system rejected the action.
    #[error("The PC did not accept the power action.")]
    Failed,
}

/// Applies a power action to the PC.
///
/// `perform` blocks. On Linux it drives `zbus::block_on`, so it must not be
/// called from inside an async runtime; the router calls it from
/// `tokio::task::spawn_blocking`.
pub trait PowerBackend: Send + Sync {
    fn perform(&self, action: PowerAction) -> Result<(), PowerError>;
}

/// `--dev` backend: refuses every action with a plain message.
pub struct RefusingPowerBackend;

impl PowerBackend for RefusingPowerBackend {
    fn perform(&self, _action: PowerAction) -> Result<(), PowerError> {
        Err(PowerError::DevRefused)
    }
}

/// Backend for platforms without a power implementation.
pub struct UnavailablePowerBackend;

impl PowerBackend for UnavailablePowerBackend {
    fn perform(&self, _action: PowerAction) -> Result<(), PowerError> {
        Err(PowerError::Unavailable)
    }
}

/// Test backend that records every action and can fail with a fixed error.
pub struct FakePowerBackend {
    actions: Mutex<Vec<PowerAction>>,
    failure: Option<PowerError>,
}

impl FakePowerBackend {
    pub fn new() -> Self {
        Self {
            actions: Mutex::new(Vec::new()),
            failure: None,
        }
    }

    pub fn failing(error: PowerError) -> Self {
        Self {
            actions: Mutex::new(Vec::new()),
            failure: Some(error),
        }
    }

    /// Every action this backend received, oldest first.
    pub fn actions(&self) -> Vec<PowerAction> {
        self.actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Default for FakePowerBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PowerBackend for FakePowerBackend {
    fn perform(&self, action: PowerAction) -> Result<(), PowerError> {
        self.actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(action);
        match self.failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// Real backend for this platform.
pub fn platform_backend() -> Arc<dyn PowerBackend> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(LinuxPowerBackend)
    }
    #[cfg(windows)]
    {
        Arc::new(WindowsPowerBackend)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Arc::new(UnavailablePowerBackend)
    }
}

/// Linux backend: logind on the system bus, non-interactive so logind never
/// waits on a polkit prompt.
#[cfg(target_os = "linux")]
pub struct LinuxPowerBackend;

#[cfg(target_os = "linux")]
impl PowerBackend for LinuxPowerBackend {
    fn perform(&self, action: PowerAction) -> Result<(), PowerError> {
        zbus::block_on(async {
            let connection = zbus::Connection::system()
                .await
                .map_err(|_| PowerError::Unavailable)?;
            // `auto` is the session of the user who runs the app. Session.Lock, not
            // Manager.LockSessions, so that other users' sessions stay as they are.
            let reply = match action {
                PowerAction::Lock => {
                    connection
                        .call_method(
                            Some("org.freedesktop.login1"),
                            "/org/freedesktop/login1/session/auto",
                            Some("org.freedesktop.login1.Session"),
                            "Lock",
                            &(),
                        )
                        .await
                }
                PowerAction::PowerOff => manager_call(&connection, "PowerOff").await,
                PowerAction::Suspend => manager_call(&connection, "Suspend").await,
                PowerAction::Restart => manager_call(&connection, "Reboot").await,
            };
            reply.map_err(map_logind_error)?;
            Ok(())
        })
    }
}

/// A logind Manager method that takes one argument: `false`, so that it does not wait for the user.
#[cfg(target_os = "linux")]
async fn manager_call(connection: &zbus::Connection, method: &str) -> zbus::Result<zbus::Message> {
    connection
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            method,
            &(false,),
        )
        .await
}

#[cfg(target_os = "linux")]
fn map_logind_error(error: zbus::Error) -> PowerError {
    match error {
        zbus::Error::MethodError(name, ..) => {
            let name = name.as_str();
            if name.ends_with("AccessDenied")
                || name.ends_with("InteractiveAuthenticationRequired")
                || name.ends_with("AuthFailed")
            {
                PowerError::Denied
            } else {
                PowerError::Failed
            }
        }
        _ => PowerError::Unavailable,
    }
}

/// Windows backend: the shutdown API for power off and restart, and the suspend
/// API for sleep. No force flags: the host asks the system politely.
#[cfg(windows)]
pub struct WindowsPowerBackend;

/// Enables `SeShutdownPrivilege` on the calling process token. Windows requires
/// this before `ExitWindowsEx` and `SetSuspendState`; without it they fail with
/// `ERROR_PRIVILEGE_NOT_HELD`. Failures map to the fixed `Denied` message.
#[cfg(windows)]
fn enable_shutdown_privilege() -> Result<(), PowerError> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, GetLastError, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::w;

    let mut token = HANDLE::default();
    unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|_| PowerError::Denied)?;
    }

    let result = (|| {
        let mut luid = LUID::default();
        unsafe { LookupPrivilegeValueW(None, w!("SeShutdownPrivilege"), &mut luid) }
            .map_err(|_| PowerError::Denied)?;
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        unsafe {
            AdjustTokenPrivileges(token, false, Some(&privileges), 0, None, None)
                .map_err(|_| PowerError::Denied)?;
            // AdjustTokenPrivileges can succeed while the privilege was not
            // actually assigned; the real outcome is in the last error.
            if GetLastError() != ERROR_SUCCESS {
                return Err(PowerError::Denied);
            }
        }
        Ok(())
    })();

    unsafe {
        let _ = CloseHandle(token);
    }
    result
}

#[cfg(windows)]
impl PowerBackend for WindowsPowerBackend {
    fn perform(&self, action: PowerAction) -> Result<(), PowerError> {
        use windows::Win32::System::Power::SetSuspendState;
        use windows::Win32::System::Shutdown::{
            EWX_POWEROFF, EWX_REBOOT, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED,
            SHTDN_REASON_MAJOR_APPLICATION,
        };
        // Locking needs no shutdown privilege, so none is asked for.
        if action != PowerAction::Lock {
            enable_shutdown_privilege()?;
        }
        let reason = SHTDN_REASON_MAJOR_APPLICATION | SHTDN_REASON_FLAG_PLANNED;
        match action {
            PowerAction::Lock => unsafe { LockWorkStation() }.map_err(|_| PowerError::Failed),
            PowerAction::PowerOff => {
                unsafe { ExitWindowsEx(EWX_POWEROFF, reason) }.map_err(|_| PowerError::Denied)
            }
            PowerAction::Restart => {
                unsafe { ExitWindowsEx(EWX_REBOOT, reason) }.map_err(|_| PowerError::Denied)
            }
            PowerAction::Suspend => {
                let ok = unsafe { SetSuspendState(0, 0, 0) };
                if ok != 0 {
                    Ok(())
                } else {
                    Err(PowerError::Failed)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_backend_records_actions_in_order() {
        let backend = FakePowerBackend::new();
        assert!(backend.actions().is_empty());
        assert_eq!(backend.perform(PowerAction::PowerOff), Ok(()));
        assert_eq!(backend.perform(PowerAction::Suspend), Ok(()));
        assert_eq!(backend.perform(PowerAction::Restart), Ok(()));
        assert_eq!(backend.perform(PowerAction::Lock), Ok(()));
        assert_eq!(
            backend.actions(),
            vec![
                PowerAction::PowerOff,
                PowerAction::Suspend,
                PowerAction::Restart,
                PowerAction::Lock
            ]
        );
    }

    #[test]
    fn refusing_backend_refuses_every_action_with_a_plain_message() {
        let backend = RefusingPowerBackend;
        for action in [
            PowerAction::PowerOff,
            PowerAction::Suspend,
            PowerAction::Restart,
            PowerAction::Lock,
        ] {
            let error = backend
                .perform(action)
                .expect_err("dev backend must refuse every action");
            assert_eq!(error, PowerError::DevRefused);
            assert_eq!(
                error.to_string(),
                "Power controls are off in development mode."
            );
        }
    }

    #[test]
    fn fake_backend_can_return_a_fixed_error_and_still_records_the_action() {
        let backend = FakePowerBackend::failing(PowerError::Failed);
        assert_eq!(
            backend.perform(PowerAction::Restart),
            Err(PowerError::Failed)
        );
        assert_eq!(backend.actions(), vec![PowerAction::Restart]);
    }

    #[test]
    fn proto_actions_map_to_host_actions_and_back() {
        assert_eq!(PowerAction::from_proto(1), Some(PowerAction::PowerOff));
        assert_eq!(PowerAction::from_proto(2), Some(PowerAction::Suspend));
        assert_eq!(PowerAction::from_proto(3), Some(PowerAction::Restart));
        assert_eq!(PowerAction::from_proto(4), Some(PowerAction::Lock));
        assert_eq!(PowerAction::from_proto(0), None);
        assert_eq!(PowerAction::from_proto(5), None);
        assert_eq!(PowerAction::from_proto(99), None);
        assert_eq!(PowerAction::from_proto(-1), None);
        assert_eq!(PowerAction::Lock.to_proto(), 4);
        for action in [
            PowerAction::PowerOff,
            PowerAction::Suspend,
            PowerAction::Restart,
            PowerAction::Lock,
        ] {
            assert_eq!(PowerAction::from_proto(action.to_proto()), Some(action));
        }
    }

    #[test]
    fn error_messages_are_short_plain_and_never_echo_system_output() {
        let cases = [
            (
                PowerError::DevRefused,
                "Power controls are off in development mode.",
            ),
            (
                PowerError::Denied,
                "The system did not allow this power action.",
            ),
            (
                PowerError::Unavailable,
                "Power controls are not available right now.",
            ),
            (
                PowerError::Failed,
                "The PC did not accept the power action.",
            ),
        ];
        for (error, expected) in cases {
            let message = error.to_string();
            assert_eq!(message, expected);
            assert!(message.len() <= 64);
            for forbidden in [
                "dbus",
                "D-Bus",
                "logind",
                "org.freedesktop",
                "error:",
                "Error",
            ] {
                assert!(
                    !message.contains(forbidden),
                    "message {message:?} leaks detail"
                );
            }
        }
    }
}
