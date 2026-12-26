//! A window that begins to move some way after its press (not in GPUI, see CHANGES.md).

use std::ffi::c_void;

use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{
        GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    },
};

/// Moves the window by as much as the pointer has gone since the press, so that the place that was
/// pressed is under the pointer again. Both places are screen pixels. Windows' own move goes by where
/// the pointer is when it begins: what came before would be missing until the button goes up.
///
/// `window` is an `HWND`; a window that is gone gives an error.
pub fn bring_along(
    window: isize,
    press: (i32, i32),
    pointer: (i32, i32),
) -> windows::core::Result<()> {
    let (x, y) = (pointer.0 - press.0, pointer.1 - press.1);
    if (x, y) == (0, 0) {
        return Ok(());
    }
    let window = HWND(window as *mut c_void);
    let mut now = RECT::default();
    // SAFETY: Both calls take a window handle, values and one writable rectangle.
    unsafe {
        GetWindowRect(window, &mut now)?;
        SetWindowPos(
            window,
            None,
            now.left + x,
            now.top + y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
}
