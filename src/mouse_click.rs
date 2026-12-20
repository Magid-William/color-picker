use crate::color::Rgb;
use crate::windows_sampling::sample_color_at;
use async_channel::{Receiver, Sender};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetWindowThreadProcessId, HC_ACTION, HHOOK, MSLLHOOKSTRUCT, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WindowFromPoint,
};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(16);

// AtomicBool - safely read/change values across different threads
static PICKING: AtomicBool = AtomicBool::new(false);
static POINTER_DOWN: AtomicBool = AtomicBool::new(false);
static POINTER_X: AtomicI32 = AtomicI32::new(0);
static POINTER_Y: AtomicI32 = AtomicI32::new(0);
static COLOR_SENDER: OnceLock<Sender<Rgb>> = OnceLock::new();

pub fn start_picking() {
    PICKING.store(true, Ordering::Relaxed);
}

pub fn cancel_picking() {
    PICKING.store(false, Ordering::Relaxed);
    POINTER_DOWN.store(false, Ordering::Relaxed);
}

pub fn current_picking_state() -> bool {
    PICKING.load(Ordering::Relaxed)
}

pub fn create_color_channel() -> Result<Receiver<Rgb>, &'static str> {
    let (sender, receiver) = async_channel::unbounded::<Rgb>(); //unbound -> A channel has a queue: it holds sent values until the receiver takes them.
    let sampler_sender = sender.clone();
    COLOR_SENDER
        .set(sender)
        .map_err(|_| "color channel already initialized")?;
    std::thread::Builder::new()
        .name("color-sampler".into())
        .spawn(move || sample_while_held(sampler_sender))
        .map_err(|_| "could not start color sampler")?;
    Ok(receiver)
}

fn sample_while_held(sender: Sender<Rgb>) {
    let mut last_sent: Option<Rgb> = None;
    let mut error_logged = false;

    loop {
        std::thread::sleep(SAMPLE_INTERVAL);

        let holding = PICKING.load(Ordering::Relaxed) && POINTER_DOWN.load(Ordering::Relaxed);
        if !holding {
            last_sent = None;
            error_logged = false;
            continue;
        }

        let x = POINTER_X.load(Ordering::Relaxed);
        let y = POINTER_Y.load(Ordering::Relaxed);
        if point_is_in_current_process(x, y) {
            continue;
        }

        match sample_color_at(x, y) {
            Ok(color) => {
                error_logged = false;
                if last_sent != Some(color) && sender.try_send(color).is_ok() {
                    last_sent = Some(color);
                }
            }
            Err(error) => {
                if !error_logged {
                    eprintln!("Sampling failed: {error}");
                    error_logged = true;
                }
            }
        }
    }
}

fn point_is_in_current_process(x: i32, y: i32) -> bool {
    let mut process_id = 0;
    unsafe {
        let window = WindowFromPoint(POINT { x, y });
        GetWindowThreadProcessId(window, Some(&mut process_id));
    }
    process_id == std::process::id()
}

fn send_color(color: Rgb) {
    if let Some(sender) = COLOR_SENDER.get() {
        if let Err(error) = sender.try_send(color) {
            eprintln!("Could not send color: {error}");
        }
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code != HC_ACTION as i32 || !PICKING.load(Ordering::Relaxed) {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    if wparam.0 == WM_LBUTTONDOWN as usize {
        let event = lparam.0 as *const MSLLHOOKSTRUCT;
        let point = unsafe { (*event).pt };

        // Ignore our app so clicking Cancel does not sample the Picker button.
        if point_is_in_current_process(point.x, point.y) {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }

        POINTER_X.store(point.x, Ordering::Relaxed);
        POINTER_Y.store(point.y, Ordering::Relaxed);
        POINTER_DOWN.store(true, Ordering::Relaxed);

        match sample_color_at(point.x, point.y) {
            Ok(color) => send_color(color),
            Err(error) => eprintln!("Sampling failed: {error}"),
        }
        return LRESULT(1);
    }

    if wparam.0 == WM_MOUSEMOVE as usize && POINTER_DOWN.load(Ordering::Relaxed) {
        let event = lparam.0 as *const MSLLHOOKSTRUCT;
        let point = unsafe { (*event).pt };
        POINTER_X.store(point.x, Ordering::Relaxed);
        POINTER_Y.store(point.y, Ordering::Relaxed);
        // Let the move through so the cursor keeps moving while held.
    }

    if wparam.0 == WM_LBUTTONUP as usize && POINTER_DOWN.load(Ordering::Relaxed) {
        let event = lparam.0 as *const MSLLHOOKSTRUCT;
        let point = unsafe { (*event).pt };

        POINTER_X.store(point.x, Ordering::Relaxed);
        POINTER_Y.store(point.y, Ordering::Relaxed);
        POINTER_DOWN.store(false, Ordering::Relaxed);

        if !point_is_in_current_process(point.x, point.y) {
            if let Ok(color) = sample_color_at(point.x, point.y) {
                send_color(color);
            }
        }
    }

    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub fn register_mouse_hook() -> windows::core::Result<HHOOK> {
    let module = unsafe { GetModuleHandleW(None) }?; //get's a handle to the current executable
    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(HINSTANCE(module.0)), 0) }
}

pub fn unregister_mouse_hook(hook: HHOOK) -> windows::core::Result<()> {
    unsafe { UnhookWindowsHookEx(hook) }
}

// WH_MOUSE_LL -> selects lo-level mouse events
// Some(mouse_hook) supplies the address of callback to Windows
// Some(HINSTANCE(module.0)) => identifies teh executable containing it
// 0 -> requests event across the desktop.
