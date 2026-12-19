//! Small jobs: the time, messages, "start with Windows", choosing a file and
//! making sure only one copy is running.

use super::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HANDLE, HWND,
};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};

const MUTEX_NAME: &str = "GlyphwallSingleInstance";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Glyphwall";

/// Lets a program without its own console print into the one it was started
/// from.
pub fn use_parent_console() {
    // SAFETY: this only fails when there is no such console, which is fine.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The local time as hours and minutes.
pub fn time_of_day() -> (u32, u32) {
    // SAFETY: the pointer is to a local value that outlives the call.
    let now = unsafe {
        let mut now = std::mem::zeroed();
        GetLocalTime(&mut now);
        now
    };
    (now.wHour.into(), now.wMinute.into())
}

pub fn message_box(text: &str) {
    let (text, title) = (wide(text), wide("Glyphwall"));
    // SAFETY: both strings are zero terminated and outlive the call.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Exists once on the computer. Dropping it lets another copy start.
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// Returns nothing when another copy is already running.
    pub fn claim() -> Option<Self> {
        let name = wide(MUTEX_NAME);
        // SAFETY: the name outlives the call, and the error is read directly
        // after it, before anything else can change it.
        unsafe {
            let handle = CreateMutexW(null(), 0, name.as_ptr());
            let taken = GetLastError() == ERROR_ALREADY_EXISTS;
            let instance = Self(handle);
            (!taken).then_some(instance)
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from CreateMutexW and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub fn starts_with_windows() -> bool {
    let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
    // SAFETY: both strings outlive the call, and no data is asked for.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    status == ERROR_SUCCESS
}

/// Adds or removes the startup entry for the current user. It is only ever
/// changed when the user picks it in the tray menu.
pub fn set_start_with_windows(enabled: bool) -> std::io::Result<()> {
    let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
    let status = if enabled {
        let program = std::env::current_exe()?;
        let command = wide(format!("\"{}\"", program.display()));
        // SAFETY: the length is in bytes and includes the ending zero.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: both strings are zero terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status as i32))
    }
}

/// Shows the "open file" window and returns the chosen path.
pub fn choose_picture(owner: HWND) -> Option<String> {
    let filter = wide("Pictures (*.png, *.jpg)\0*.png;*.jpg;*.jpeg\0");
    let title = wide("Choose a picture");
    let mut path = [0u16; 1024];
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: every buffer in the description outlives the call, and the
    // length of the path buffer is its real length.
    let chosen = unsafe { GetOpenFileNameW(&mut dialog) } != 0;
    let length = path.iter().position(|&unit| unit == 0).unwrap_or(0);
    chosen.then(|| String::from_utf16_lossy(&path[..length]))
}
