//! The few calls to Windows that GPUI does not make for this window: round corners and the colour of its edge,
//! Windows' own frame in the panel's colour behind all of it, a new height and place in one step without taking
//! the focus, and where the screen ends. Elsewhere they do nothing.
//!
//! It is the route that passed on Windows in the test window (its `--grow frame --no-sysmenu`), with the place
//! rule of app 1.3.x (`dlpack_shell::window`).

use std::cell::Cell;

use dlpack_kit::gpui::Window;
use dlpack_shell::window::Moved;

/// Windows' name for the window, 0 where there is none.
pub type Handle = isize;

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use std::ffi::c_void;

    use dlpack_kit::gpui::Window;
    use dlpack_shell::window::{BACKGROUND, EDGE, Moved, top_for};

    use super::Handle;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowPos(hwnd: Handle, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn RedrawWindow(hwnd: Handle, rect: *const c_void, region: isize, flags: u32) -> i32;
        fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
        fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
        fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
        fn MonitorFromWindow(hwnd: Handle, flags: u32) -> isize;
        fn MonitorFromRect(rect: *const Rect, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: Handle, attr: u32, value: *const c_void, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: Handle, margins: *const Margins) -> i32;
    }

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const RDW_INVALIDATE: u32 = 0x0001;
    const RDW_UPDATENOW: u32 = 0x0100;
    const GWL_STYLE: i32 = -16;
    const WS_SYSMENU: isize = 0x0008_0000;
    const MONITOR_DEFAULTTONULL: u32 = 0;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWCP_ROUND: u32 = 2;

    /// Windows writes a colour as blue, green, red.
    fn colour([r, g, b]: [u8; 3]) -> u32 {
        (u32::from(b) << 16) | (u32::from(g) << 8) | u32::from(r)
    }

    pub fn handle(window: &Window) -> Handle {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
            _ => 0,
        }
    }

    pub fn dress(hwnd: Handle) {
        if hwnd == 0 {
            return;
        }
        let set = |attr: u32, value: u32| {
            // SAFETY: a live window of this thread, and a value of the four bytes the attribute takes.
            unsafe { DwmSetWindowAttribute(hwnd, attr, (&raw const value).cast(), 4) };
        };
        // Windows 11 rounds the corners, Windows 10 knows none of the three and leaves its square edge
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set(DWMWA_BORDER_COLOR, colour(EDGE));
        // Windows' own frame in the panel's colour behind the whole window: what the program has not drawn yet
        // while the window grows shows that colour and not the desktop
        set(DWMWA_CAPTION_COLOR, colour(BACKGROUND));
        let all = Margins {
            left: -1,
            right: -1,
            top: -1,
            bottom: -1,
        };
        // SAFETY: a live window of this thread; the calls only read what they are given.
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &all);
            // without Windows' own title buttons, which flashed at the start of app 1.2.0
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(hwnd, GWL_STYLE, style & !WS_SYSMENU);
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, 0, 0, 0, 0, 0, keep | SWP_FRAMECHANGED);
        }
    }

    /// The window on the screen, and how much taller it is than what the program draws in.
    fn rects(hwnd: Handle) -> (Rect, i32, i32) {
        let (mut outer, mut inner) = (Rect::default(), Rect::default());
        // SAFETY: a live window of this thread, and two places to write into.
        unsafe {
            GetWindowRect(hwnd, &mut outer);
            GetClientRect(hwnd, &mut inner);
        }
        let wider = (outer.right - outer.left) - (inner.right - inner.left);
        let taller = (outer.bottom - outer.top) - (inner.bottom - inner.top);
        (outer, wider, taller)
    }

    /// The screen the window is on, without its taskbar.
    fn work(hwnd: Handle) -> Option<Rect> {
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            ..Default::default()
        };
        // SAFETY: a live window of this thread; the info says how large it is.
        let found = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
        (found != 0).then_some(info.work)
    }

    pub fn tallest(hwnd: Handle) -> Option<i32> {
        if hwnd == 0 {
            return None;
        }
        let (_, _, taller) = rects(hwnd);
        work(hwnd).map(|work| work.bottom - work.top - taller)
    }

    pub fn fit(hwnd: Handle, wide: i32, tall: i32, home: &Cell<Moved>) {
        if hwnd == 0 {
            return;
        }
        let (outer, wider, taller) = rects(hwnd);
        let mut top = outer.top;
        if let Some(work) = work(hwnd) {
            let mut moved = home.get();
            top = top_for(outer.top, tall + taller, work.top, work.bottom, &mut moved);
            home.set(moved);
        }
        let same_size = outer.right - outer.left == wide + wider && outer.bottom - outer.top == tall + taller;
        if same_size && top == outer.top {
            return;
        }
        let stay = if top == outer.top { SWP_NOMOVE } else { 0 };
        // SAFETY: a live window of this thread.
        unsafe {
            // place and height in one step, so nothing under the window shows in between
            let flags = stay | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, 0, outer.left, top, wide + wider, tall + taller, flags);
            RedrawWindow(hwnd, std::ptr::null(), 0, RDW_INVALIDATE | RDW_UPDATENOW);
        }
    }

    pub fn move_to(hwnd: Handle, x: i32, y: i32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let (outer, ..) = rects(hwnd);
        let there = Rect {
            left: x,
            top: y,
            right: x + (outer.right - outer.left),
            bottom: y + (outer.bottom - outer.top),
        };
        // SAFETY: a rectangle to read, and a live window of this thread.
        unsafe {
            if MonitorFromRect(&there, MONITOR_DEFAULTTONULL) == 0 {
                return false;
            }
            SetWindowPos(hwnd, 0, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        true
    }
}

#[cfg(not(windows))]
mod imp {
    use std::cell::Cell;

    use dlpack_kit::gpui::Window;
    use dlpack_shell::window::Moved;

    use super::Handle;

    pub fn handle(_window: &Window) -> Handle {
        0
    }
    pub fn dress(_hwnd: Handle) {}
    pub fn tallest(_hwnd: Handle) -> Option<i32> {
        None
    }
    pub fn fit(_hwnd: Handle, _wide: i32, _tall: i32, _home: &Cell<Moved>) {}
    pub fn move_to(_hwnd: Handle, _x: i32, _y: i32) -> bool {
        false
    }
}

/// Windows' name for this window.
pub fn handle(window: &Window) -> Handle {
    imp::handle(window)
}

/// Once, before the window is shown: round corners, the edge in the page's colour, Windows' own frame in the
/// panel's colour behind everything, and none of Windows' title buttons.
pub fn dress(hwnd: Handle) {
    imp::dress(hwnd);
}

/// How tall the window's inside can be on its screen, in the screen's pixels. None where Windows is not asked.
pub fn tallest(hwnd: Handle) -> Option<i32> {
    imp::tallest(hwnd)
}

/// Gives the window an inside of this many of the screen's pixels and draws it before returning, without taking
/// the focus. It goes up only as far as it must to stay on its screen and comes back as it gets shorter, unless
/// the player has moved it meanwhile: `home` remembers that between calls.
///
/// Not to be called while the window is drawn: Windows answers into the program before this returns.
pub fn fit(hwnd: Handle, wide: i32, tall: i32, home: &Cell<Moved>) {
    imp::fit(hwnd, wide, tall, home);
}

/// Puts the window's corner at this place of the desktop, as the old version says after an update. False if no
/// screen is there any more, and then nothing is done.
pub fn move_to(hwnd: Handle, x: i32, y: i32) -> bool {
    imp::move_to(hwnd, x, y)
}
