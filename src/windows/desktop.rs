//! Puts our window between the wallpaper and the desktop icons.
//!
//! Explorer draws the desktop in a window called Progman. An undocumented
//! message makes it split off a window called WorkerW, which holds only the
//! wallpaper. Where that window ends up depends on the version of Windows:
//!
//! - Windows 10 and early Windows 11: WorkerW is a separate window behind the
//!   icons. Our window becomes its child.
//! - Windows 11 24H2 and later: the icons and WorkerW are both children of
//!   Progman. Our window becomes a third child, placed between them.

use super::wide;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CBT_CREATEWNDW, CallNextHookEx, EnumThreadWindows, EnumWindows, FindWindowExW, FindWindowW,
    GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, HCBT_CREATEWND, HHOOK, IsWindow, IsZoomed, LWA_ALPHA,
    SM_CXSCREEN, SM_CYSCREEN, SMTO_NORMAL, SW_HIDE, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW, SetLayeredWindowAttributes,
    SetParent, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindow, UnhookWindowsHookEx,
    WH_CBT, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
};

/// Asks Progman to split off the wallpaper window.
const SPLIT_WALLPAPER: u32 = 0x052C;
/// The window class that macroquad uses.
const WINDOW_CLASS: &str = "MINIQUADAPP";
/// A place where no screen can be.
const OUTSIDE: i32 = -32000;
/// After signing in, our program can start before the desktop is ready.
const PATIENCE: Duration = Duration::from_secs(30);

/// macroquad always shows its window as soon as it exists: a small, empty one
/// with a title bar. While this value lives, new windows of this thread are
/// created far outside the screen, so nobody sees that.
pub struct StartHidden(HHOOK);

impl StartHidden {
    pub fn new() -> Self {
        unsafe extern "system" fn created(code: i32, window: WPARAM, details: LPARAM) -> LRESULT {
            // SAFETY: for this code Windows passes the address of a
            // CBT_CREATEWNDW, and its creation data may be changed.
            unsafe {
                if code == HCBT_CREATEWND as i32 && class_name(window as HWND) == WINDOW_CLASS {
                    let creation = (*(details as *const CBT_CREATEWNDW)).lpcs;
                    if !creation.is_null() {
                        (*creation).x = OUTSIDE;
                        (*creation).y = OUTSIDE;
                    }
                }
                CallNextHookEx(null_mut(), code, window, details)
            }
        }

        // SAFETY: the hook is a function of this program, and only for this
        // thread.
        Self(unsafe { SetWindowsHookExW(WH_CBT, Some(created), null_mut(), GetCurrentThreadId()) })
    }
}

impl Drop for StartHidden {
    fn drop(&mut self) {
        // SAFETY: the hook came from SetWindowsHookExW and is removed once.
        unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Our window, attached to the desktop.
pub struct Desktop {
    window: HWND,
    parent: HWND,
}

impl Desktop {
    /// Finds the window macroquad made and moves it behind the icons. It stays
    /// hidden until `show`.
    pub fn attach() -> Result<Self, String> {
        let window = own_window().ok_or("Could not find the program's own window.")?;
        // SAFETY: the window belongs to this thread.
        unsafe { ShowWindow(window, SW_HIDE) };
        let start = Instant::now();
        loop {
            match attach_window(window) {
                Ok(parent) => {
                    let desktop = Self { window, parent };
                    desktop.fit();
                    return Ok(desktop);
                }
                Err(error) if start.elapsed() > PATIENCE => return Err(error),
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    }

    pub fn show(&self) {
        // SAFETY: the window is only used by number.
        unsafe { ShowWindow(self.window, SW_SHOWNA) };
    }

    /// False after Explorer restarts, because that destroys our window too.
    pub fn is_alive(&self) -> bool {
        // SAFETY: the call accepts any value, also a window that is gone.
        unsafe { IsWindow(self.window) != 0 }
    }

    /// Covers the main screen again if its size changed.
    pub fn fit(&self) {
        let (width, height) = screen_size();
        // SAFETY: both windows are only used by number, and the pointers are
        // to local values that outlive the calls.
        unsafe {
            let mut now: RECT = std::mem::zeroed();
            GetWindowRect(self.window, &mut now);
            let wanted = (0, 0, width, height);
            if (now.left, now.top, now.right, now.bottom) == wanted {
                return;
            }
            // The main screen starts at 0, 0, but the parent may start further
            // to the left when there is another screen.
            let mut corner = POINT { x: 0, y: 0 };
            MapWindowPoints(null_mut(), self.parent, &mut corner, 1);
            SetWindowPos(
                self.window,
                null_mut(),
                corner.x,
                corner.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }

    /// True when the window in front hides the whole wallpaper.
    pub fn is_covered(&self) -> bool {
        // SAFETY: windows are only used by number. If one closes in between,
        // the calls fail and the rectangle stays empty.
        unsafe {
            let front = GetForegroundWindow();
            if front.is_null() || is_desktop(front) {
                return false;
            }
            let (width, height) = screen_size();
            let mut area: RECT = std::mem::zeroed();
            GetWindowRect(front, &mut area);
            let fills =
                area.left <= 0 && area.top <= 0 && area.right >= width && area.bottom >= height;
            let on_main_screen = area.left < width && area.right > 0 && area.top < height;
            fills || (IsZoomed(front) != 0 && on_main_screen)
        }
    }
}

/// The size of the main screen in pixels.
fn screen_size() -> (i32, i32) {
    // SAFETY: these calls only read two numbers.
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// The mouse on the main screen. Our window gets no mouse messages, because
/// the desktop icons are in front of it.
pub fn pointer() -> Option<(f32, f32)> {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: the pointer is to a local value that outlives the call.
    let found = unsafe { GetCursorPos(&mut point) } != 0;
    let (width, height) = screen_size();
    let inside = (0..width).contains(&point.x) && (0..height).contains(&point.y);
    (found && inside).then_some((point.x as f32, point.y as f32))
}

fn class_name(window: HWND) -> String {
    let mut buffer = [0u16; 64];
    // SAFETY: the length passed is the real length of the buffer.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

fn is_desktop(window: HWND) -> bool {
    matches!(
        class_name(window).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd"
    )
}

fn find_child(parent: HWND, class: &str) -> HWND {
    let class = wide(class);
    // SAFETY: the class name is alive during the call.
    unsafe { FindWindowExW(parent, null_mut(), class.as_ptr(), null()) }
}

fn own_window() -> Option<HWND> {
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> i32 {
        if class_name(window) == WINDOW_CLASS {
            // SAFETY: `found` is the address passed by `own_window` below.
            unsafe { *(found as *mut HWND) = window };
            return 0;
        }
        1
    }

    let mut found: HWND = null_mut();
    // SAFETY: `found` outlives the call, which ends before it returns.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(visit),
            &mut found as *mut HWND as LPARAM,
        );
    }
    (!found.is_null()).then_some(found)
}

/// The separate WorkerW of older versions: the one right behind the window
/// that holds the icons.
fn separate_worker() -> HWND {
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> i32 {
        if find_child(window, "SHELLDLL_DefView").is_null() {
            return 1;
        }
        let class = wide("WorkerW");
        // SAFETY: `found` is the address passed by `separate_worker` below,
        // and the class name is alive during the call.
        unsafe {
            *(found as *mut HWND) = FindWindowExW(null_mut(), window, class.as_ptr(), null());
        }
        0
    }

    let mut found: HWND = null_mut();
    // SAFETY: `found` outlives the call, which ends before it returns.
    unsafe { EnumWindows(Some(visit), &mut found as *mut HWND as LPARAM) };
    found
}

/// Returns the new parent window.
fn attach_window(window: HWND) -> Result<HWND, String> {
    let class = wide("Progman");
    // SAFETY: every window is only used by number, so a window that closes
    // makes a call fail but cannot corrupt memory.
    unsafe {
        let progman = FindWindowW(class.as_ptr(), null());
        if progman.is_null() {
            return Err("Could not find the Windows desktop.".to_string());
        }
        let mut answer = 0;
        SendMessageTimeoutW(
            progman,
            SPLIT_WALLPAPER,
            0xD,
            0x1,
            SMTO_NORMAL,
            1000,
            &mut answer,
        );

        let icons = find_child(progman, "SHELLDLL_DefView");
        let worker = find_child(progman, "WorkerW");
        let progman_style = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32;
        let newer = progman_style & WS_EX_NOREDIRECTIONBITMAP != 0 && !icons.is_null();
        let parent = if newer { progman } else { separate_worker() };
        if parent.is_null() {
            return Err("Windows did not make room behind the desktop icons.".to_string());
        }

        // A plain child window: no title bar, no taskbar button, no focus.
        let style = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        SetWindowLongPtrW(window, GWL_STYLE, style as isize);
        let mut extended = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if newer {
            // Progman has no picture of its own for us to draw on, so our
            // window must bring one: that is what "layered" does.
            extended |= WS_EX_LAYERED;
        }
        SetWindowLongPtrW(window, GWL_EXSTYLE, extended as isize);
        if newer {
            SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
        }

        if SetParent(window, parent).is_null() {
            return Err("Windows did not accept the wallpaper window.".to_string());
        }
        if newer {
            // Front to back: icons, our window, the old wallpaper.
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(window, icons, 0, 0, 0, 0, keep);
            if !worker.is_null() {
                SetWindowPos(worker, window, 0, 0, 0, 0, keep);
            }
        }
        Ok(parent)
    }
}
