//! The desk of Windows: the visible windows in their stacking order, the one in
//! front, and the calls that bring a window forward and minimise one. Compiled
//! for Windows only; not run on a Windows desktop here.

use std::ffi::c_void;

use async_trait::async_trait;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows::core::BOOL;

use super::{Desk, DeskError, Window};

/// The desk of this Windows PC.
pub struct WinDesk;

fn window_of(hwnd: HWND) -> Window {
    let mut pid = 0u32;
    // SAFETY: the handle is one Windows gave in this process.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        Window {
            id: (hwnd.0 as isize).to_string(),
            pid,
            minimized: IsIconic(hwnd).as_bool(),
        }
    }
}

/// The handle of a window id made by `window_of`.
fn handle(id: &str) -> Result<HWND, DeskError> {
    id.parse::<isize>()
        .map(|value| HWND(value as *mut c_void))
        .map_err(|_| DeskError::Failed)
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the vector passed to `EnumWindows` below, borrowed for that call only.
    let windows = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
    // SAFETY: the handle is the one Windows just gave.
    if unsafe { IsWindowVisible(window).as_bool() } {
        windows.push(window);
    }
    BOOL(1)
}

#[async_trait]
impl Desk for WinDesk {
    async fn windows(&self) -> Result<Vec<Window>, DeskError> {
        tokio::task::spawn_blocking(|| {
            let mut found: Vec<HWND> = Vec::new();
            // SAFETY: the callback gets a pointer to `found`, which outlives the call.
            unsafe {
                let _ = EnumWindows(
                    Some(collect),
                    LPARAM(std::ptr::from_mut(&mut found) as isize),
                );
            }
            // Windows lists them top first; the last one is the most recently raised.
            found
                .iter()
                .rev()
                .map(|hwnd| window_of(*hwnd))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| DeskError::Failed)
    }

    async fn front(&self) -> Result<Option<Window>, DeskError> {
        // SAFETY: no arguments; the answer may be the null handle.
        let hwnd = unsafe { GetForegroundWindow() };
        Ok((!hwnd.0.is_null()).then(|| window_of(hwnd)))
    }

    async fn raise(&self, target: &Window) -> Result<(), DeskError> {
        let hwnd = handle(&target.id)?;
        // SAFETY: the handle is a window of this process's desktop, from `windows`.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if SetForegroundWindow(hwnd).as_bool() {
                Ok(())
            } else {
                Err(DeskError::Failed)
            }
        }
    }

    async fn back(
        &self,
        before: Option<&Window>,
        program: &Window,
        minimise: bool,
    ) -> Result<(), DeskError> {
        if let Some(before) = before {
            let hwnd = handle(&before.id)?;
            // SAFETY: the handle is a window that was in front a moment ago.
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
        if minimise {
            let hwnd = handle(&program.id)?;
            // SAFETY: the handle is the program's window, from `windows`.
            unsafe {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
        Ok(())
    }
}
