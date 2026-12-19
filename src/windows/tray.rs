//! The tray icon and its menu. They run on their own thread, because an open
//! menu stops its thread until it closes, and the wallpaper must keep moving.

use super::{system, wide};
use crate::command::{Command, send};
use crate::font;
use crate::options::load_picture;
use crate::palette::PALETTES;
use crate::scenes::SceneKind;
use crate::settings::{GlyphSize, Settings};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HMENU, MF_CHECKED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP,
    WNDCLASSW,
};

const WINDOW_CLASS: &str = "GlyphwallTray";
/// Sent by the tray icon when the mouse is used on it.
const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const ICON_SIDE: usize = 32;

const MENU_CLOCK: usize = 1;
const MENU_PICTURE: usize = 2;
const MENU_AUTOSTART: usize = 3;
const MENU_QUIT: usize = 4;
const MENU_CUT_OUT: usize = 5;
const MENU_MOUSE: usize = 6;
/// Each group of choices has its own range of numbers.
const MENU_SCENES: usize = 100;
const MENU_PALETTES: usize = 200;
const MENU_SIZES: usize = 300;

/// The settings in use, so the menu can put a check mark next to them.
static CURRENT: Mutex<Option<Settings>> = Mutex::new(None);

thread_local! {
    /// The message Explorer sends after it restarts and forgets all icons.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// The hidden window behind the tray icon. Dropping it removes the icon and
/// ends its thread.
pub struct Tray {
    window: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn start(settings: &Settings) -> Result<Self, String> {
        show_settings(settings);
        let (ready_sender, ready) = mpsc::channel();
        let thread = thread::spawn(move || run(&ready_sender));
        match ready.recv() {
            Ok(Some(window)) => Ok(Self {
                window,
                thread: Some(thread),
            }),
            _ => Err("Windows did not create the tray icon.".to_string()),
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: posting a message is safe even if the window is gone.
        unsafe { PostMessageW(self.window as HWND, WM_CLOSE, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Tells the menu which settings are in use now.
pub fn show_settings(settings: &Settings) {
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(settings.clone());
}

fn current_settings() -> Settings {
    CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// Creates the hidden window, then handles its messages until it closes.
fn run(ready: &mpsc::Sender<Option<isize>>) {
    let class = wide(WINDOW_CLASS);
    let taskbar_message = wide("TaskbarCreated");
    // SAFETY: the strings and the class description outlive their use, and the
    // window is only touched by this thread, which also runs its loop.
    unsafe {
        let instance = GetModuleHandleW(null());
        TASKBAR_CREATED.set(RegisterWindowMessageW(taskbar_message.as_ptr()));
        let description = WNDCLASSW {
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&description);
        // Never shown. It exists only to receive messages.
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            let _ = ready.send(None);
            return;
        }
        add_icon(window);
        let _ = ready.send(Some(window as isize));

        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        ..Default::default()
    }
}

/// # Safety
/// `window` must be a live window owned by this thread.
unsafe fn add_icon(window: HWND) {
    // Windows wants blue, green, red, alpha; the icon is drawn as red first.
    let mut pixels = font::icon(ICON_SIDE);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    // One bit per pixel; all zero means "use the alpha channel everywhere".
    let mask = [0u8; ICON_SIDE * ICON_SIDE / 8];

    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    for (slot, unit) in data.szTip.iter_mut().zip(wide("Glyphwall")) {
        *slot = unit;
    }
    // SAFETY: both buffers have the size that a 32 by 32, 32 bit icon needs.
    unsafe {
        data.hIcon = CreateIcon(
            null_mut(),
            ICON_SIDE as i32,
            ICON_SIDE as i32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr(),
        );
        Shell_NotifyIconW(NIM_ADD, &data);
    }
}

fn add_item(menu: HMENU, id: usize, label: &str, checked: bool) {
    let label = wide(label);
    let flags = if checked {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    // SAFETY: the label is alive during the call, which copies it.
    unsafe { AppendMenuW(menu, flags, id, label.as_ptr()) };
}

/// Adds a submenu with one check mark. The numbers count up from `first`.
fn add_group<'a>(
    menu: HMENU,
    label: &str,
    first: usize,
    names: impl Iterator<Item = &'a str>,
    chosen: &str,
) {
    let label = wide(label);
    // SAFETY: the submenu belongs to `menu` from here on, and is destroyed
    // together with it.
    unsafe {
        let group = CreatePopupMenu();
        for (index, name) in names.enumerate() {
            add_item(group, first + index, &title_case(name), name == chosen);
        }
        AppendMenuW(menu, MF_POPUP, group as usize, label.as_ptr());
    }
}

fn title_case(name: &str) -> String {
    let (first, rest) = name.split_at(name.len().min(1));
    first.to_uppercase() + rest
}

/// # Safety
/// `window` must be a live window owned by this thread.
unsafe fn show_menu(window: HWND) {
    let settings = current_settings();
    let autostart = system::starts_with_windows();

    // SAFETY: the menu is created, used and destroyed here.
    let choice = unsafe {
        let menu = CreatePopupMenu();
        let scenes = SceneKind::ALL.iter().map(|scene| scene.name());
        let palettes = PALETTES.iter().map(|palette| palette.name);
        let sizes = GlyphSize::ALL.into_iter().map(GlyphSize::name);
        add_group(menu, "Scene", MENU_SCENES, scenes, settings.scene.name());
        let palette = PALETTES[settings.palette].name;
        add_group(menu, "Colors", MENU_PALETTES, palettes, palette);
        add_group(menu, "Text size", MENU_SIZES, sizes, settings.size.name());
        add_item(menu, MENU_CLOCK, "Clock", settings.clock);
        add_item(menu, MENU_MOUSE, "Mouse effects", settings.mouse);
        add_item(menu, MENU_PICTURE, "Choose a picture...", false);
        add_item(menu, MENU_CUT_OUT, "Cut out the subject", settings.cut_out);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add_item(menu, MENU_AUTOSTART, "Start with Windows", autostart);
        add_item(menu, MENU_QUIT, "Quit", false);

        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        // Without this the menu stays open after clicking somewhere else.
        SetForegroundWindow(window);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            window,
            null(),
        );
        DestroyMenu(menu);
        choice as usize
    };

    match choice {
        MENU_CLOCK => send(Command::Clock(!settings.clock)),
        MENU_MOUSE => send(Command::Mouse(!settings.mouse)),
        MENU_PICTURE => choose_picture(window),
        MENU_CUT_OUT => send(Command::CutOut(!settings.cut_out)),
        MENU_AUTOSTART => {
            if let Err(error) = system::set_start_with_windows(!autostart) {
                system::message_box(&format!("Could not change the startup setting: {error}"));
            }
        }
        MENU_QUIT => send(Command::Quit),
        _ => send_choice(choice, &settings),
    }
}

/// Handles the three groups of choices.
fn send_choice(choice: usize, settings: &Settings) {
    if let Some(&size) = choice
        .checked_sub(MENU_SIZES)
        .and_then(|index| GlyphSize::ALL.get(index))
    {
        send(Command::Size(size));
    } else if let Some(palette) = choice
        .checked_sub(MENU_PALETTES)
        .filter(|&index| index < PALETTES.len())
    {
        send(Command::Palette(palette));
    } else if let Some(&scene) = choice
        .checked_sub(MENU_SCENES)
        .and_then(|index| SceneKind::ALL.get(index))
        && scene != settings.scene
    {
        send(Command::Scene(scene));
    }
}

fn choose_picture(window: HWND) {
    let Some(path) = system::choose_picture(window) else {
        return;
    };
    send(Command::Loading(true));
    match load_picture(&path) {
        Ok(picture) => send(Command::Picture(picture, Some(path))),
        Err(error) => {
            send(Command::Loading(false));
            system::message_box(&error);
        }
    }
}

/// Windows calls this for every message sent to the hidden window.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows passes a live window that belongs to this thread.
    unsafe {
        match message {
            // The mouse event is in the low part of `lparam`.
            WM_TRAY => {
                if matches!((lparam as u32) & 0xffff, WM_LBUTTONUP | WM_RBUTTONUP) {
                    show_menu(window);
                }
            }
            WM_CLOSE => {
                DestroyWindow(window);
            }
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
                PostQuitMessage(0);
            }
            other if other == TASKBAR_CREATED.get() => add_icon(window),
            other => return DefWindowProcW(window, other, wparam, lparam),
        }
    }
    0
}
