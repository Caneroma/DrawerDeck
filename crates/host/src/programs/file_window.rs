//! The file window of Windows itself (`IFileOpenDialog`).

use std::path::PathBuf;

use ::windows::Win32::Foundation::ERROR_CANCELLED;
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use ::windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use ::windows::core::HSTRING;

use super::NoFileWindow;

/// Shows the window on a thread of its own, which has the single-threaded COM it needs, and
/// waits for the person. `Ok(None)`: they closed it.
pub(super) fn choose(folder: bool, title: &str) -> Result<Option<PathBuf>, NoFileWindow> {
    let title = HSTRING::from(title);
    std::thread::spawn(move || {
        // SAFETY: the thread is new and ours: COM is set up on it once and taken down once,
        // after `ask` has dropped every COM object it made.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|_| NoFileWindow)?;
            let chosen = ask(folder, &title);
            CoUninitialize();
            chosen
        }
    })
    .join()
    .unwrap_or(Err(NoFileWindow))
}

/// # Safety
/// COM is set up on the calling thread.
unsafe fn ask(folder: bool, title: &HSTRING) -> Result<Option<PathBuf>, NoFileWindow> {
    // SAFETY: COM is set up; the dialog and its item are used on this thread only, and the name
    // Windows hands out is copied before it is freed with the call that belongs to it.
    unsafe {
        let show = || -> ::windows::core::Result<PathBuf> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            // A chosen shortcut stays the shortcut.
            let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS;
            if folder {
                options |= FOS_PICKFOLDERS;
            }
            dialog.SetOptions(options)?;
            dialog.SetTitle(title)?;
            dialog.Show(None)?;
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_hstring();
            CoTaskMemFree(Some(name.0.cast()));
            Ok(PathBuf::from(path.to_os_string()))
        };
        match show() {
            Ok(path) => Ok(Some(path)),
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
            Err(_) => Err(NoFileWindow),
        }
    }
}
