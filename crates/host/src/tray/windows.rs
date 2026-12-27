//! The icon beside the clock on Windows: a hidden window with its message loop on a
//! thread of its own, the icon in the notification area and its menu, the one copy for
//! each data folder, and the app's window brought to the front. What needs no Windows is
//! in `plain.rs`. What the app hears goes out as a `Signal` through the callback, and it
//! is never waited for inside the window procedure.
//!
//! Every `unsafe` block is in this file, each with a SAFETY line. A handle is released in
//! one place only: the icon is removed and its picture destroyed when the window is
//! destroyed, the name is given back once, and the window class is unregistered at the end.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, RGBQUAD,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CREATESTRUCTW, CreateIconIndirect, CreatePopupMenu,
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
    EnumWindows, FindWindowW, GWLP_USERDATA, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextW, GetWindowThreadProcessId, HICON, HMENU, ICONINFO, IsIconic, IsWindowVisible,
    KillTimer, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SMTO_ABORTIFHUNG, SW_RESTORE,
    SendMessageTimeoutW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow,
    TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, UnregisterClassW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_ENDSESSION,
    WM_NCCREATE, WM_NULL, WM_QUERYENDSESSION, WM_TIMER, WNDCLASSEXW,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use super::icon::{self, Pixmap};
use super::menu::{Device, Menu};
use super::plain::{self, Asked, Claim, Gesture, Item, Presence};
use super::{Config, Signal, Start, bus_name};

/// The messages this window gets besides the system's own. `WM_APP` and up belong to the app.
const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
const WM_OPEN: u32 = WM_APP + 3;
/// The timers: the icon's tries to get onto the taskbar, and the search for the window.
const TIMER_ADD: usize = 1;
const TIMER_RAISE: usize = 2;
/// The icon's number within this window.
const ICON_ID: u32 = 1;

/// What the app and the thread's own steps ask of the thread. The window is told that a command
/// waits with a message, so the window procedure only ever takes what is waiting.
enum Command {
    /// The devices with a connection open, as (id, name).
    Devices(Vec<Device>),
    Notify(SyncSender<bool>),
    /// The system's message with these words, sent and not waited for.
    Show(String, String),
    Raise,
    Release(SyncSender<()>),
    Claim,
    Stop,
}

#[derive(Default)]
struct Shared {
    available: AtomicBool,
    closing: AtomicBool,
}

/// Sends the system's messages through the icon. Clones of it are kept by whoever tells the person
/// something; it sends nothing once the icon is gone.
#[derive(Clone)]
pub struct Messenger {
    commands: Sender<Command>,
    window: isize,
}

impl Messenger {
    /// Shows the system's message with `title` and `line`. Returns at once.
    pub fn show(&self, title: &str, line: &str) {
        send(
            &self.commands,
            self.window,
            Command::Show(title.to_string(), line.to_string()),
        );
    }
}

/// The running icon. Dropping it takes the icon away and gives the name back.
pub struct Tray {
    commands: Sender<Command>,
    shared: Arc<Shared>,
    /// The hidden window, as a number so that the struct can be sent between threads.
    window: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// A way to show the system's messages through this icon.
    pub fn messenger(&self) -> Messenger {
        Messenger {
            commands: self.commands.clone(),
            window: self.window,
        }
    }

    /// Whether the icon stands beside the clock now.
    pub fn available(&self) -> bool {
        self.shared.available.load(Ordering::SeqCst)
    }

    /// The devices with a connection open, as (id, name): the menu lists them and the tooltip counts them.
    pub fn set_devices(&self, devices: &[(String, String)]) {
        let devices = devices
            .iter()
            .map(|(id, name)| Device {
                id: id.clone(),
                name: name.clone(),
            })
            .collect();
        send(&self.commands, self.window, Command::Devices(devices));
    }

    /// Shows the system's message that the app is still running. False when nothing took it.
    pub fn notify_still_running(&self) -> bool {
        let (reply, answer) = sync_channel(1);
        send(&self.commands, self.window, Command::Notify(reply));
        answer.recv_timeout(plain::CALL_TIMEOUT).unwrap_or(false)
    }

    /// Brings the app's window that just opened to the front.
    pub fn raise_window(&self) {
        send(&self.commands, self.window, Command::Raise);
    }

    /// The app is ending: from now on a second start is told to take over itself.
    pub fn closing(&self) {
        self.shared.closing.store(true, Ordering::SeqCst);
    }

    /// Gives the app's name back at once, so that a new copy started by this one does not hand
    /// itself over to it.
    pub fn release_name(&self) {
        let (reply, answer) = sync_channel(1);
        send(&self.commands, self.window, Command::Release(reply));
        let _ = answer.recv_timeout(plain::CALL_TIMEOUT);
    }

    /// Takes the name again after `release_name`.
    pub fn claim_name(&self) {
        send(&self.commands, self.window, Command::Claim);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        send(&self.commands, self.window, Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Queues `command` for the window and wakes the window so that it takes the command.
fn send(commands: &Sender<Command>, window: isize, command: Command) {
    let _ = commands.send(command);
    wake(window);
}

fn wake(window: isize) {
    // SAFETY: PostMessageW only queues a message for the window. A window that is gone makes the
    // call fail, and that failure is the command's own loss, which the queue already reports as sent.
    unsafe {
        let _ = PostMessageW(Some(hwnd(window)), WM_WAKE, WPARAM(0), LPARAM(0));
    }
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut c_void)
}

enum Outcome {
    Running(isize),
    AlreadyRunning,
    NoBus,
}

pub fn start(config: Config, on_signal: Box<dyn Fn(Signal) + Send>) -> Start {
    let (commands, command_rx) = channel();
    let (ready, outcome) = sync_channel(1);
    let shared = Arc::new(Shared::default());
    let thread = {
        let shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("deck-tray".to_string())
            .spawn(move || run(config, on_signal, command_rx, shared, ready))
    };
    let Ok(thread) = thread else {
        return Start::NoBus;
    };
    match outcome.recv_timeout(plain::CALL_TIMEOUT * 4) {
        Ok(Outcome::Running(window)) => Start::Running(Tray {
            commands,
            shared,
            window,
            thread: Some(thread),
        }),
        Ok(Outcome::AlreadyRunning) => {
            let _ = thread.join();
            Start::AlreadyRunning
        }
        Ok(Outcome::NoBus) => {
            let _ = thread.join();
            Start::NoBus
        }
        // The thread has not answered in time; it is left to end by itself.
        Err(_) => Start::NoBus,
    }
}

/// The thread's whole life: the one-copy check, the icon and its window, and the loop that
/// runs them until the window is destroyed.
fn run(
    config: Config,
    on_signal: Box<dyn Fn(Signal) + Send>,
    commands: Receiver<Command>,
    shared: Arc<Shared>,
    ready: SyncSender<Outcome>,
) {
    let bus = bus_name(&config.data_dir);
    let (mutex_name, class) = (plain::mutex_name(&bus), plain::class_name(&bus));
    let Some(mutex) = claim_at_start(&mutex_name, &class, config.open_other) else {
        let _ = ready.send(Outcome::AlreadyRunning);
        return;
    };
    let Some(icon) = make_icon(&config.icon_rgba, config.icon_side) else {
        close(mutex);
        let _ = ready.send(Outcome::NoBus);
        return;
    };
    // SAFETY: the name is a string of this process, read before the call returns.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let state = Box::into_raw(Box::new(State {
        commands,
        shared,
        on_signal,
        mutex_name,
        menu: RefCell::new(Menu::default()),
        presence: RefCell::new(Presence::default()),
        icon: Cell::new(Some(icon)),
        mutex: Cell::new(Some(mutex)),
        taskbar_created,
        raise_looks: Cell::new(0),
        own_pid: std::process::id(),
    }));
    let window = create_window(state, &class);
    match window {
        Some(window) => {
            let _ = ready.send(Outcome::Running(window.0 as isize));
            message_loop();
        }
        None => {
            let _ = ready.send(Outcome::NoBus);
        }
    }
    // SAFETY: the window is destroyed or was never made, so no message reaches the state again,
    // and this thread is the only one that made the box.
    let state = unsafe { Box::from_raw(state) };
    state.release();
    unregister_class(&class);
}

/// Takes the one copy for this data folder, or asks the running copy to open its window.
fn claim_at_start(mutex_name: &str, class: &str, open_other: bool) -> Option<HANDLE> {
    let mut held = None;
    let started = std::time::Instant::now();
    let claim = plain::claim_name(
        open_other,
        || match take_name(mutex_name) {
            Some(handle) => {
                held = Some(handle);
                true
            }
            None => false,
        },
        |wait| ask_running(class, wait),
        std::thread::sleep,
        || started.elapsed(),
    );
    match claim {
        Claim::Ours => held,
        Claim::Theirs => None,
    }
}

/// The name, when no other copy holds it. The handle is closed again when it was not ours.
fn take_name(mutex_name: &str) -> Option<HANDLE> {
    let name = HSTRING::from(mutex_name);
    // SAFETY: the name is a valid string for the call; no security attributes are given.
    let handle = unsafe { CreateMutexW(None, false, &name) }.ok()?;
    // SAFETY: reads the error code that the call above left for this thread; nothing ran in between.
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if existed {
        close(handle);
        None
    } else {
        Some(handle)
    }
}

fn close(handle: HANDLE) {
    // SAFETY: the handle is one this thread made and closes exactly once: the caller takes it out
    // of its owner before this call.
    unsafe {
        let _ = CloseHandle(handle);
    }
}

/// Asks the running copy with this window class to open its window. Its answer is `None` when it
/// gave none in time, or when no window of it was found.
fn ask_running(class: &str, wait: std::time::Duration) -> Asked {
    let class = HSTRING::from(class);
    // SAFETY: the class name is a valid string for the call; no window title is searched for.
    let Ok(window) = (unsafe { FindWindowW(&class, PCWSTR::null()) }) else {
        return Asked::Unanswered;
    };
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid place for the call to write the process id into.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    // SAFETY: lets the other copy take the front for the window it is about to show. A refusal
    // leaves the front as it is.
    unsafe {
        let _ = AllowSetForegroundWindow(pid);
    }
    let mut answer: usize = 0;
    // SAFETY: the window belongs to another copy; the call waits at most `wait`, and returns
    // at once for a window that does not answer (SMTO_ABORTIFHUNG). `answer` is valid to write.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_OPEN,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            wait.as_millis() as u32,
            Some(&mut answer),
        )
    };
    plain::asked((sent.0 != 0).then_some(answer))
}

/// The app's icon, made from the brand mark at the size the taskbar asks for.
fn make_icon(rgba: &[u8], side: u32) -> Option<HICON> {
    // SAFETY: GetSystemMetrics reads a number. The app's manifest makes it per-monitor DPI aware,
    // so the number is the small icon's size at the scale of the monitor it is on.
    let asked = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(0) as u32;
    // Drawn at exactly that size, so that it is sharp at every scale the taskbar uses.
    let pixmap = icon::for_size(rgba, side, asked)?;
    picture_icon(&pixmap)
}

/// An icon made from one picture with its alpha channel: a 32-bit colour bitmap, and a mask that
/// is clear, which the alpha channel makes unused.
fn picture_icon(pixmap: &Pixmap) -> Option<HICON> {
    let side = pixmap.0;
    let bytes = icon::bgra(pixmap);
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: side,
        // Negative: the rows run from the top, as the picture is written.
        biHeight: -side,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let info = BITMAPINFO {
        bmiHeader: header,
        bmiColors: [RGBQUAD::default()],
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: `info` is a complete header for a bitmap of `side` x `side` 32-bit pixels, and `bits`
    // is written with the address of its pixels, which live until the bitmap is deleted below.
    let color =
        unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        // SAFETY: `color` was made above and is deleted once, here.
        unsafe {
            let _ = DeleteObject(color.into());
        }
        return None;
    }
    // SAFETY: the bitmap holds side * side * 4 bytes at `bits`, which is exactly the length of
    // `bytes`; the two do not overlap, as `bytes` is ours.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), bits as *mut u8, bytes.len());
    }
    // One bit per pixel, each row padded to a whole word, all clear.
    let row_bytes = (side as usize).div_ceil(16) * 2;
    let clear = vec![0u8; row_bytes * side as usize];
    // SAFETY: a mask of the same size, one bit deep, whose bits are read from `clear`: the call
    // copies them, and `clear` lives until the call returns.
    let mask = unsafe { CreateBitmap(side, side, 1, 1, Some(clear.as_ptr().cast())) };
    if mask.is_invalid() {
        // SAFETY: `color` is deleted once, here, on this failure path only.
        unsafe {
            let _ = DeleteObject(color.into());
        }
        return None;
    }
    let icon_info = ICONINFO {
        fIcon: BOOL(1),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    // SAFETY: `icon_info` names two valid bitmaps. The system copies them, so both are deleted
    // below whether or not the icon was made.
    let icon = unsafe { CreateIconIndirect(&icon_info) };
    // SAFETY: each bitmap is deleted exactly once, after the icon took its copy.
    unsafe {
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
    }
    icon.ok()
}

/// Registers the window class and makes the hidden window. The state is handed over with the
/// window's creation and is read by the window procedure from then on.
fn create_window(state: *mut State, class: &str) -> Option<HWND> {
    // SAFETY: the module handle of this program, for the calls below; the call takes no pointers.
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
    let instance = HINSTANCE(module.0);
    let class_name = HSTRING::from(class);
    let wanted = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: instance,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `wanted` and the name it points at live for the call. A class that is already
    // registered makes the call fail, and the window is then made from that class.
    unsafe {
        RegisterClassExW(&wanted);
    }
    // SAFETY: the class is registered above; the state box is handed over here and read only by
    // the window procedure, which takes it out of the window's own data.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            &class_name,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            Some(state as *const c_void),
        )
    }
    .ok()
}

/// Unregisters the class that `create_window` registered for this program's module. The window
/// of the class is destroyed by now.
fn unregister_class(class: &str) {
    let class_name = HSTRING::from(class);
    // SAFETY: the module handle of this program, the same one that the class was registered with.
    let Ok(module) = (unsafe { GetModuleHandleW(PCWSTR::null()) }) else {
        return;
    };
    // SAFETY: the class name is valid for the call, and the module is the one that registered it.
    unsafe {
        let _ = UnregisterClassW(&class_name, Some(HINSTANCE(module.0)));
    }
}

/// Runs the messages of this thread until the window is destroyed.
fn message_loop() {
    loop {
        let mut message = MSG::default();
        // SAFETY: `message` is a valid place for the call to write into; no filter is given.
        let got = unsafe { GetMessageW(&mut message, None, 0, 0) };
        // Zero is the quit message, and minus one an error: both end the loop.
        if got.0 <= 0 {
            break;
        }
        // SAFETY: `message` came from GetMessageW on this thread.
        unsafe {
            DispatchMessageW(&message);
        }
    }
}

/// What the window keeps for its life. It lives in the window's data, and the window procedure
/// hands out only shared references to it, so that a message which arrives while a handler is
/// inside a Win32 call (the menu's loop, a wait for Explorer, the window's own destruction) finds
/// no exclusive borrow in the way. The rule that holds: the mutable parts are `Cell`s and
/// `RefCell`s, and a `RefCell` is borrowed for one statement that calls nothing which can send
/// a message (no Win32 call, no callback), so no borrow is ever held across one.
struct State {
    commands: Receiver<Command>,
    shared: Arc<Shared>,
    on_signal: Box<dyn Fn(Signal) + Send>,
    mutex_name: String,
    menu: RefCell<Menu>,
    presence: RefCell<Presence>,
    icon: Cell<Option<HICON>>,
    mutex: Cell<Option<HANDLE>>,
    taskbar_created: u32,
    raise_looks: Cell<u32>,
    own_pid: u32,
}

impl State {
    fn signal(&self, signal: Signal) {
        (self.on_signal)(signal);
    }

    /// Frees what the app made: the picture of the icon and the name. Runs once, when the window
    /// is destroyed; a second call finds nothing left.
    fn release(&self) {
        if let Some(icon) = self.icon.take() {
            // SAFETY: the icon was made by `picture_icon` and is destroyed once here; the icon was
            // removed from the notification area before the window was destroyed.
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
        if let Some(handle) = self.mutex.take() {
            close(handle);
        }
    }

    /// The icon's data for the window: its identity, which the system needs for every change.
    fn data(window: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: ICON_ID,
            ..Default::default()
        }
    }

    /// Puts the icon on the taskbar, with its version 4 behaviour. False when the taskbar is not there.
    fn add_icon(&self, window: HWND) -> bool {
        let Some(icon) = self.icon.get() else {
            return false;
        };
        let mut data = Self::data(window);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        self.set_tip(&mut data);
        // SAFETY: `data` is complete for the icon of this window; the system copies what it takes.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool();
        if added {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            // SAFETY: as above; this sets the version the icon's messages come in.
            let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
        }
        added
    }

    /// Writes the tooltip, which follows the devices, into `data`.
    fn set_tip(&self, data: &mut NOTIFYICONDATAW) {
        let count = self.menu.borrow().count();
        copy_units(&mut data.szTip, &plain::tip(count));
    }

    /// The tooltip follows the devices. The show-tip flag keeps it: Windows hides a version 4
    /// icon's tooltip without it.
    fn update_tip(&self, window: HWND) {
        let mut data = Self::data(window);
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        self.set_tip(&mut data);
        // SAFETY: `data` names this window's icon; the change is copied by the system.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    /// Shows a balloon from the icon, with the tooltip kept. False when the system took nothing.
    fn balloon(&self, window: HWND, title: &str, line: &str) -> bool {
        let (title, line) = plain::balloon(title, line);
        let mut data = Self::data(window);
        data.uFlags = NIF_INFO | NIF_TIP | NIF_SHOWTIP;
        self.set_tip(&mut data);
        copy_units(&mut data.szInfoTitle, &title);
        copy_units(&mut data.szInfo, &line);
        data.dwInfoFlags = NIIF_INFO;
        // SAFETY: `data` names this window's icon; the words are copied by the system.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    /// The icon is on the taskbar or not: a change is told to the app once.
    fn set_taskbar(&self, on: bool) {
        let changed = self.presence.borrow_mut().heard(on);
        if let Some(now) = changed {
            self.shared.available.store(now, Ordering::SeqCst);
            self.signal(Signal::Available(now));
        }
    }

    /// The taskbar did not take the icon: it is tried again on each tick for twenty seconds.
    fn wait_for_taskbar(&self, window: HWND) {
        self.presence.borrow_mut().wait();
        // SAFETY: a timer of this window with the id of the icon's tries; setting it again only restarts it.
        unsafe {
            SetTimer(
                Some(window),
                TIMER_ADD,
                plain::RETRY_EVERY.as_millis() as u32,
                None,
            );
        }
    }

    /// Puts the icon back on the taskbar after an attempt, or waits for the next try.
    fn put_on_taskbar(&self, window: HWND) {
        if self.add_icon(window) {
            self.set_taskbar(true);
        } else {
            self.set_taskbar(false);
            self.wait_for_taskbar(window);
        }
    }

    /// The devices' list changed: the menu takes it, and the tooltip follows when it is on the taskbar.
    fn devices(&self, window: HWND, devices: Vec<Device>) {
        let changed = self.menu.borrow_mut().set_devices(&devices);
        let on_taskbar = self.presence.borrow().on_taskbar();
        if changed && on_taskbar {
            self.update_tip(window);
        }
    }

    /// Takes the name again for the window's copy, when it does not hold it.
    fn claim(&self) {
        if self.mutex.get().is_none() {
            self.mutex.set(take_name(&self.mutex_name));
        }
    }

    /// Shows the menu at `anchor` and does what the row chosen asks, if one was.
    fn show_menu_at(&self, window: HWND, anchor: (i32, i32)) {
        let items = plain::items(&self.menu.borrow());
        let chosen = show_menu(window, &items, anchor);
        if let Some(id) = chosen {
            let signal = self.menu.borrow().clicked(id);
            if let Some(signal) = signal {
                self.signal(signal);
            }
        }
    }
}

/// Copies `units` into `dest` and leaves the rest zero, which ends the text.
fn copy_units(dest: &mut [u16], units: &[u16]) {
    let count = units.len().min(dest.len().saturating_sub(1));
    dest[..count].copy_from_slice(&units[..count]);
    dest[count..].fill(0);
}

/// The window's state, or none when the window has none (it was never made, or it is ending).
///
/// SAFETY of the returned reference: it is shared, and the state's mutable parts are cells (see
/// `State`), so any number of these may be alive together, also across a nested message.
unsafe fn state_at<'a>(window: HWND) -> Option<&'a State> {
    // SAFETY: the window's data is the state box that `run` made, and it lives until `run` ends,
    // which is after the window is destroyed.
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const State;
    // SAFETY: a non-null pointer is that box, valid as above.
    unsafe { state.as_ref() }
}

/// The window procedure. It never unwinds into the system: a panic in a handler is caught here,
/// and the system then does its default for the message.
unsafe extern "system" fn wnd_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the system calls this with the window and the parameters of the message, as it
    // promises for a window procedure; `handle` makes no other assumption.
    let handled = catch_unwind(AssertUnwindSafe(|| unsafe {
        handle(window, message, wparam, lparam)
    }));
    match handled {
        Ok(Some(result)) => result,
        _ => {
            // SAFETY: the default procedure takes the parameters the system gave.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// What the window does with a message. `None` leaves it to the default procedure.
///
/// SAFETY: `window` is a window of this program, as the window procedure receives it.
unsafe fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    if message == WM_NCCREATE {
        // SAFETY: for this message `lparam` is the CREATESTRUCTW that CreateWindowExW made, and its
        // parameter is the state box handed over in `create_window`.
        unsafe {
            let create = lparam.0 as *const CREATESTRUCTW;
            SetWindowLongPtrW(window, GWLP_USERDATA, (*create).lpCreateParams as isize);
        }
        return None;
    }
    // SAFETY: see `state_at`.
    let state = unsafe { state_at(window) }?;
    if message == state.taskbar_created {
        // Explorer started anew: the icon is gone until it is put back.
        state.set_taskbar(false);
        state.put_on_taskbar(window);
        return Some(LRESULT(0));
    }
    match message {
        WM_CREATE => {
            state.put_on_taskbar(window);
            Some(LRESULT(0))
        }
        WM_TRAY => {
            // Version 4: the low word of lParam is the event, and wParam holds where it was.
            let event = (lparam.0 as u32) & 0xFFFF;
            match plain::gesture(event) {
                Gesture::Open => state.signal(Signal::Open),
                Gesture::Menu => state.show_menu_at(window, plain::anchor(wparam.0)),
                Gesture::Nothing => {}
            }
            Some(LRESULT(0))
        }
        WM_WAKE => {
            while let Ok(command) = state.commands.try_recv() {
                match command {
                    Command::Devices(devices) => state.devices(window, devices),
                    Command::Notify(reply) => {
                        let sent = state.balloon(
                            window,
                            plain::STILL_RUNNING_TITLE,
                            plain::STILL_RUNNING_LINE,
                        );
                        let _ = reply.send(sent);
                    }
                    Command::Show(title, line) => {
                        state.balloon(window, &title, &line);
                    }
                    Command::Raise => {
                        state.raise_looks.set(plain::RAISE_LOOKS);
                        // SAFETY: a timer of this window that looks for the app's window until it finds it.
                        unsafe {
                            SetTimer(
                                Some(window),
                                TIMER_RAISE,
                                plain::RAISE_GAP.as_millis() as u32,
                                None,
                            );
                        }
                    }
                    Command::Release(reply) => {
                        if let Some(handle) = state.mutex.take() {
                            close(handle);
                        }
                        let _ = reply.send(());
                    }
                    Command::Claim => state.claim(),
                    Command::Stop => {
                        // SAFETY: destroys this window, the thread's own; WM_DESTROY runs inside
                        // the call and finds the state with no borrow in the way.
                        unsafe {
                            let _ = DestroyWindow(window);
                        }
                        break;
                    }
                }
            }
            Some(LRESULT(0))
        }
        WM_OPEN => {
            // A second start asks for the window. It is refused while the app is ending.
            let closing = state.shared.closing.load(Ordering::SeqCst);
            if !closing {
                state.signal(Signal::Open);
            }
            Some(LRESULT(plain::open_answer(closing) as isize))
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ADD {
                let due = state.presence.borrow_mut().tick();
                if due {
                    let added = state.add_icon(window);
                    state.set_taskbar(added);
                }
                if !state.presence.borrow().waiting() {
                    // SAFETY: stops the timer of this window that tried the taskbar.
                    unsafe {
                        let _ = KillTimer(Some(window), TIMER_ADD);
                    }
                }
            } else if wparam.0 == TIMER_RAISE {
                let found = raise_own_window(state.own_pid);
                let looks = state.raise_looks.get().saturating_sub(1);
                state.raise_looks.set(looks);
                if found || looks == 0 {
                    // SAFETY: stops the timer of this window that looked for the app's window.
                    unsafe {
                        let _ = KillTimer(Some(window), TIMER_RAISE);
                    }
                }
            }
            Some(LRESULT(0))
        }
        WM_CLOSE => {
            // Closing the hidden window (taskkill without /F, an installer, a cleaning tool) must
            // not leave the app without its icon: it is a request to quit, and the app's own end
            // takes the icon away. The window is not destroyed here.
            state.signal(Signal::Quit);
            Some(LRESULT(0))
        }
        WM_QUERYENDSESSION => Some(LRESULT(1)),
        WM_ENDSESSION if wparam.0 != 0 => {
            // SAFETY: the session ends: the window is destroyed, and WM_DESTROY removes the icon.
            unsafe {
                let _ = DestroyWindow(window);
            }
            Some(LRESULT(0))
        }
        WM_DESTROY => {
            if state.icon.get().is_some() {
                let data = State::data(window);
                // SAFETY: removes this window's icon while the window still exists, as the system requires.
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
            }
            state.release();
            // SAFETY: ends the loop of this thread, which is the only one that runs it.
            unsafe {
                PostQuitMessage(0);
            }
            Some(LRESULT(0))
        }
        _ => None,
    }
}

/// Shows the menu at `anchor` and gives back the row that was chosen, if any.
fn show_menu(window: HWND, items: &[Item], anchor: (i32, i32)) -> Option<i32> {
    let menu = build_menu(items)?;
    // SAFETY: the window is brought to the front first, as the system asks for a menu of an icon, so
    // that the menu closes when the user clicks away from it.
    unsafe {
        let _ = SetForegroundWindow(window);
    }
    // SAFETY: `menu` was made above and is used only here; the call returns when the menu closes.
    let chosen = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            anchor.0,
            anchor.1,
            None,
            window,
            None,
        )
    };
    // SAFETY: a message that the window sends itself after the menu, so that the system takes the
    // menu away the usual way when the user clicked away.
    unsafe {
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
    }
    // SAFETY: destroys the menu made above, and the lists under it, once.
    unsafe {
        let _ = DestroyMenu(menu);
    }
    (chosen.0 > 0).then_some(chosen.0)
}

/// The menu as the system draws it. A list that could not be made is destroyed with the menu above it.
fn build_menu(items: &[Item]) -> Option<HMENU> {
    // SAFETY: the call takes no pointers and gives a new menu, which the caller destroys.
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    for item in items {
        if append(menu, item).is_none() {
            // SAFETY: destroys the menu made above, once, on this failure path.
            unsafe {
                let _ = DestroyMenu(menu);
            }
            return None;
        }
    }
    Some(menu)
}

fn append(menu: HMENU, item: &Item) -> Option<()> {
    match item {
        Item::Said(words) => append_text(menu, MF_STRING | MF_GRAYED, 0, words),
        Item::Action(id, words) => append_text(menu, MF_STRING, *id as usize, words),
        Item::Line => {
            // SAFETY: a separator takes no text; the menu is the one made by `build_menu`.
            unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) }.ok()
        }
        Item::List(words, under) => {
            let sub = build_menu(under)?;
            let text = HSTRING::from(words.as_str());
            // SAFETY: the sub menu is handed to `menu`, which then owns it; `text` lives for the call.
            let added = unsafe { AppendMenuW(menu, MF_POPUP, sub.0 as usize, &text) };
            if added.is_err() {
                // SAFETY: the sub menu was not taken by `menu`, so it is destroyed here, once.
                unsafe {
                    let _ = DestroyMenu(sub);
                }
                return None;
            }
            Some(())
        }
    }
}

fn append_text(
    menu: HMENU,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
    id: usize,
    words: &str,
) -> Option<()> {
    let text = HSTRING::from(words);
    // SAFETY: `text` lives for the call; the item is added to the menu made by `build_menu`.
    unsafe { AppendMenuW(menu, flags, id, &text) }.ok()
}

/// Finds the window of the app's own process and brings it to the front. False while it is not
/// there (a window that has only just been made is found a moment later).
fn raise_own_window(own_pid: u32) -> bool {
    struct Search {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn check(window: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` is the address of the `Search` that lives on the caller's stack for the
        // whole of the EnumWindows call, and nothing else uses it meanwhile.
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        let mut pid = 0u32;
        let mut title = [0u16; 256];
        // SAFETY: `pid` and `title` are valid places for the calls to write into.
        let length = unsafe {
            GetWindowThreadProcessId(window, Some(&mut pid));
            GetWindowTextW(window, &mut title)
        };
        let text = String::from_utf16_lossy(&title[..length.clamp(0, 256) as usize]);
        // SAFETY: a query about the window.
        let shown = unsafe { IsWindowVisible(window) }.as_bool();
        if shown && plain::is_own_window(pid, search.pid, &text) {
            search.found = Some(window);
            // Zero stops the enumeration.
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut search = Search {
        pid: own_pid,
        found: None,
    };
    // SAFETY: `check` takes the address of `search`, which outlives the call. The call's own
    // result is ignored: it reports the stop that `check` asks for.
    unsafe {
        let _ = EnumWindows(Some(check), LPARAM(&mut search as *mut Search as isize));
    }
    let Some(window) = search.found else {
        return false;
    };
    // SAFETY: the window was found above, and is brought to the front: restored if it is minimised.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
    }
    true
}
