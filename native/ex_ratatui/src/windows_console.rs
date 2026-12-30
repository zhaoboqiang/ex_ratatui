//! Windows console input-mode handling.
//!
//! crossterm's Windows backend reads key events as `INPUT_RECORD`s through the
//! console API, which only works while the console synthesizes virtual-key
//! records. When `ENABLE_VIRTUAL_TERMINAL_INPUT` is set on the input buffer —
//! the BEAM's own tty driver leaves it on — the console instead delivers VT
//! bytes (`ESC [ A`) one character at a time, and arrows, function keys and
//! Ctrl+C all degrade into stray `Char` events. `init_terminal` therefore
//! clears the flag for the duration of a session and `restore_terminal` puts
//! the original mode back.

/// Not in older `windows-sys` releases; the value is stable (`WinCon.h`).
const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

#[cfg(windows)]
fn open_input() -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    // CONIN$ names the input buffer itself, unlike STDIN, which may be a pipe.
    let handle = unsafe {
        CreateFileW(
            windows_sys::w!("CONIN$"),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: `handle` is a live handle from a successful `CreateFileW` and is
    // closed exactly once, when the `OwnedHandle` drops.
    Some(unsafe { OwnedHandle::from_raw_handle(handle as _) })
}

/// Clears `ENABLE_VIRTUAL_TERMINAL_INPUT` on the console input buffer and
/// returns the mode as it was, so `restore_console_mode` can put it back.
/// `None` when the process has no console (redirected stdin, CI).
#[cfg(windows)]
pub(crate) fn clear_virtual_terminal_input() -> Option<u32> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{GetConsoleMode, SetConsoleMode};

    let handle = open_input()?;
    let mut mode = 0u32;
    // SAFETY: the handle is open on the console input buffer and `mode` is a
    // writable `CONSOLE_MODE`.
    if unsafe { GetConsoleMode(handle.as_raw_handle(), &mut mode) } == 0 {
        return None;
    }
    if mode & ENABLE_VIRTUAL_TERMINAL_INPUT != 0 {
        // SAFETY: same handle, the mode read above with one flag cleared.
        unsafe {
            SetConsoleMode(
                handle.as_raw_handle(),
                mode & !ENABLE_VIRTUAL_TERMINAL_INPUT,
            )
        };
    }
    Some(mode)
}

/// Puts back a mode returned by `clear_virtual_terminal_input`. A no-op for
/// `None`.
#[cfg(windows)]
pub(crate) fn restore_console_mode(mode: Option<u32>) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::SetConsoleMode;

    let Some(mode) = mode else { return };
    let Some(handle) = open_input() else { return };
    // SAFETY: the handle is open on the console input buffer and `mode` was a
    // valid console mode when it was read.
    unsafe { SetConsoleMode(handle.as_raw_handle(), mode) };
}

#[cfg(not(windows))]
pub(crate) fn clear_virtual_terminal_input() -> Option<u32> {
    None
}

#[cfg(not(windows))]
pub(crate) fn restore_console_mode(_mode: Option<u32>) {}
