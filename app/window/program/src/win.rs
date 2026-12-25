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

/// How a window lies on the desktop, in the screen's pixels. No window is needed for this.
///
/// GPUI leaves Windows' thin edge around the part the program draws in, and Windows may keep a strip around
/// that which is not seen. App 1.3.x drew to the very edge that is seen and Windows laid its thin edge over
/// the page. So the window is counted by what is seen of it: that is what has the design's size and the
/// player's place.
#[cfg_attr(not(windows), allow(dead_code))]
mod lies {
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    impl Rect {
        fn holds(&self, inside: Rect) -> bool {
            self.left <= inside.left
                && self.top <= inside.top
                && inside.right <= self.right
                && inside.bottom <= self.bottom
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Lies {
        /// What Windows calls the window.
        pub outer: Rect,
        /// What is seen of it, the thin edge included.
        pub seen: Rect,
        /// The part the program draws in.
        pub inner: Rect,
    }

    impl Lies {
        /// `measured`: what Windows says is seen, where it fits. Without it GPUI's rule holds: the thin edge,
        /// `edge` px, lies around the part that is drawn in.
        pub fn new(outer: Rect, inner: Rect, measured: Option<Rect>, edge: i32) -> Lies {
            let by_rule = Rect {
                left: (inner.left - edge).max(outer.left),
                top: (inner.top - edge).max(outer.top),
                right: (inner.right + edge).min(outer.right),
                bottom: (inner.bottom + edge).min(outer.bottom),
            };
            let seen = measured
                .filter(|seen| outer.holds(*seen) && seen.holds(inner))
                .unwrap_or(by_rule);
            Lies { outer, seen, inner }
        }

        /// How far the part that is drawn in begins to the right of and under the corner that is seen.
        pub fn edge(&self) -> (i32, i32) {
            (self.inner.left - self.seen.left, self.inner.top - self.seen.top)
        }

        /// What Windows has to be asked for so that `seen` is what is seen of the window.
        pub fn outer_for(&self, seen: Rect) -> Rect {
            Rect {
                left: seen.left - (self.seen.left - self.outer.left),
                top: seen.top - (self.seen.top - self.outer.top),
                right: seen.right + (self.outer.right - self.seen.right),
                bottom: seen.bottom + (self.outer.bottom - self.seen.bottom),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn rect(left: i32, top: i32, wide: i32, tall: i32) -> Rect {
            Rect {
                left,
                top,
                right: left + wide,
                bottom: top + tall,
            }
        }

        /// The laptop at 150 %: a frame of 3 px at the sides and below, of which 2 are seen, and 2 seen above.
        fn laptop() -> (Rect, Rect) {
            (rect(859, 434, 846, 269), rect(862, 436, 840, 264))
        }

        #[test]
        fn what_is_seen_is_the_inside_and_the_thin_edge() {
            let (outer, inner) = laptop();
            // as the first run on Windows had it: 844x268 seen around an inside of 840x264
            let lies = Lies::new(outer, inner, None, 2);
            assert_eq!(lies.seen, rect(860, 434, 844, 268));
            assert_eq!(lies.edge(), (2, 2));
            // Windows' own word is taken where it fits
            assert_eq!(Lies::new(outer, inner, Some(rect(860, 434, 844, 268)), 1), lies);
            // a hidden window on Windows 10 is said to be seen whole, the strip around it too: that fits
            assert_eq!(Lies::new(outer, inner, Some(outer), 1).seen, outer);
            // nonsense does not
            assert_eq!(Lies::new(outer, inner, Some(rect(0, 0, 0, 0)), 2), lies);
            assert_eq!(Lies::new(outer, inner, Some(rect(0, 0, 5000, 5000)), 2), lies);
        }

        #[test]
        fn the_window_is_asked_for_by_what_is_seen_of_it() {
            let (outer, inner) = laptop();
            let lies = Lies::new(outer, inner, None, 2);
            // 840x264 seen at the same corner: 4 px less each way, the inside will be 836x260
            assert_eq!(lies.outer_for(rect(860, 434, 840, 264)), rect(859, 434, 842, 265));
            // the old version's place is the corner that is seen
            assert_eq!(lies.outer_for(rect(100, 50, 844, 268)), rect(99, 50, 846, 269));
        }

        #[test]
        fn without_an_edge_all_three_are_one() {
            let all = rect(10, 20, 560, 176);
            let lies = Lies::new(all, all, None, 0);
            assert_eq!((lies.seen, lies.edge()), (all, (0, 0)));
            assert_eq!(lies.outer_for(rect(0, 0, 560, 300)), rect(0, 0, 560, 300));
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use std::ffi::c_void;

    use dlpack_kit::gpui::Window;
    use dlpack_shell::window::{BACKGROUND, EDGE, Moved, top_for};

    use super::lies::{Lies, Rect};
    use super::{Handle, Told};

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
        fn ClientToScreen(hwnd: Handle, point: *mut [i32; 2]) -> i32;
        fn IsWindowVisible(hwnd: Handle) -> i32;
        fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
        fn MonitorFromWindow(hwnd: Handle, flags: u32) -> isize;
        fn MonitorFromRect(rect: *const Rect, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: Handle, attr: u32, value: *const c_void, size: u32) -> i32;
        fn DwmGetWindowAttribute(hwnd: Handle, attr: u32, value: *mut c_void, size: u32) -> i32;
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
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_VISIBLE_FRAME_BORDER_THICKNESS: u32 = 37;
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

    /// What Windows says is seen of a window that is shown. For a hidden one Windows 10 names the whole window.
    fn measured(hwnd: Handle) -> Option<Rect> {
        let mut seen = Rect::default();
        // SAFETY: a live window of this thread; the attribute is a rectangle of 16 bytes.
        let known = unsafe {
            IsWindowVisible(hwnd) != 0
                && DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), 16) == 0
        };
        known.then_some(seen)
    }

    /// How the window lies on the desktop now.
    fn lies(hwnd: Handle) -> Lies {
        let (mut outer, mut client, mut corner) = (Rect::default(), Rect::default(), [0, 0]);
        let mut edge = 0u32;
        // SAFETY: a live window of this thread, and places to write into; the attribute is a number of
        // four bytes.
        let known = unsafe {
            GetWindowRect(hwnd, &mut outer);
            GetClientRect(hwnd, &mut client);
            ClientToScreen(hwnd, &mut corner);
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_VISIBLE_FRAME_BORDER_THICKNESS,
                (&raw mut edge).cast(),
                4,
            ) == 0
        };
        let inner = Rect {
            left: corner[0],
            top: corner[1],
            right: corner[0] + client.right,
            bottom: corner[1] + client.bottom,
        };
        // Windows 10 does not know the question and has an edge of 1 px
        let edge = if known { edge.min(8) as i32 } else { 1 };
        Lies::new(outer, inner, measured(hwnd), edge)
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
        work(hwnd).map(|work| work.bottom - work.top)
    }

    pub fn edge(hwnd: Handle) -> Told {
        if hwnd == 0 {
            return Told::default();
        }
        Told {
            edge: lies(hwnd).edge(),
            // SAFETY: a live window of this thread.
            shown: unsafe { IsWindowVisible(hwnd) } != 0,
        }
    }

    pub fn fit(hwnd: Handle, wide: i32, tall: i32, home: &Cell<Moved>) {
        if hwnd == 0 {
            return;
        }
        let lies = lies(hwnd);
        let seen = lies.seen;
        let mut top = seen.top;
        if let Some(work) = work(hwnd) {
            let mut moved = home.get();
            top = top_for(seen.top, tall, work.top, work.bottom, &mut moved);
            home.set(moved);
        }
        let same_size = seen.right - seen.left == wide && seen.bottom - seen.top == tall;
        if same_size && top == seen.top {
            return;
        }
        let stay = if top == seen.top { SWP_NOMOVE } else { 0 };
        let to = lies.outer_for(Rect {
            left: seen.left,
            top,
            right: seen.left + wide,
            bottom: top + tall,
        });
        // SAFETY: a live window of this thread.
        unsafe {
            // place and height in one step, so nothing under the window shows in between
            let flags = stay | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(
                hwnd,
                0,
                to.left,
                to.top,
                to.right - to.left,
                to.bottom - to.top,
                flags,
            );
            RedrawWindow(hwnd, std::ptr::null(), 0, RDW_INVALIDATE | RDW_UPDATENOW);
        }
    }

    pub fn move_to(hwnd: Handle, x: i32, y: i32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let lies = lies(hwnd);
        let seen = lies.seen;
        let there = Rect {
            left: x,
            top: y,
            right: x + (seen.right - seen.left),
            bottom: y + (seen.bottom - seen.top),
        };
        let to = lies.outer_for(there);
        // SAFETY: a rectangle to read, and a live window of this thread.
        unsafe {
            if MonitorFromRect(&there, MONITOR_DEFAULTTONULL) == 0 {
                return false;
            }
            SetWindowPos(
                hwnd,
                0,
                to.left,
                to.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        true
    }
}

#[cfg(not(windows))]
mod imp {
    use std::cell::Cell;

    use dlpack_kit::gpui::Window;
    use dlpack_shell::window::Moved;

    use super::{Handle, Told};

    pub fn handle(_window: &Window) -> Handle {
        0
    }
    pub fn dress(_hwnd: Handle) {}
    pub fn tallest(_hwnd: Handle) -> Option<i32> {
        None
    }
    pub fn edge(_hwnd: Handle) -> Told {
        Told::default()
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

/// How tall the window can be on its screen, in the screen's pixels. None where Windows is not asked.
pub fn tallest(hwnd: Handle) -> Option<i32> {
    imp::tallest(hwnd)
}

/// How far the part the program draws in begins to the right of and under the corner that is seen of the
/// window, in the screen's pixels: Windows' thin edge. The page of app 1.3.x began at that corner, under the
/// edge, so the window draws that much further left and up.
///
/// Every picture needs it, and the answer comes from the part of Windows that puts all windows on the screen
/// together. A picture that waits for that comes late, and the screen shows the one before it once more. So
/// Windows is asked once, and again when the window comes to a screen with another scaling.
#[derive(Default)]
pub struct Edge(Option<(f32, (i32, i32))>);

/// What Windows says about the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    edge: (i32, i32),
    /// Of a hidden window Windows 10 does not know all: that answer is not kept.
    shown: bool,
}

impl Edge {
    /// The edge of the window, which is on a screen with this scaling.
    pub fn of(&mut self, hwnd: Handle, scale: f32) -> (i32, i32) {
        self.kept(scale, || imp::edge(hwnd))
    }

    fn kept(&mut self, scale: f32, ask: impl FnOnce() -> Told) -> (i32, i32) {
        if let Some((of, edge)) = self.0
            && of == scale
        {
            return edge;
        }
        let told = ask();
        self.0 = told.shown.then_some((scale, told.edge));
        told.edge
    }
}

/// Makes what is seen of the window this many of the screen's pixels and draws it before returning, without
/// taking the focus. It goes up only as far as it must to stay on its screen and comes back as it gets shorter, unless
/// the player has moved it meanwhile: `home` remembers that between calls.
///
/// Not to be called while the window is drawn: Windows answers into the program before this returns.
pub fn fit(hwnd: Handle, wide: i32, tall: i32, home: &Cell<Moved>) {
    imp::fit(hwnd, wide, tall, home);
}

/// Puts the corner that is seen of the window at this place of the desktop, as the old version says after an update. False if no
/// screen is there any more, and then nothing is done.
pub fn move_to(hwnd: Handle, x: i32, y: i32) -> bool {
    imp::move_to(hwnd, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_asked_about_its_edge_once_and_not_at_every_picture() {
        let asked = Cell::new(0);
        let mut edge = Edge::default();
        let mut at = |scale, px, shown| {
            edge.kept(scale, || {
                asked.set(asked.get() + 1);
                Told {
                    edge: (px, px),
                    shown,
                }
            })
        };
        // a hidden window is asked about again
        assert_eq!(at(1.5, 1, false), (1, 1));
        assert_eq!(at(1.5, 2, true), (2, 2));
        assert_eq!(asked.get(), 2);
        for _ in 0..100 {
            assert_eq!(at(1.5, 9, true), (2, 2));
        }
        assert_eq!(asked.get(), 2);
        // on a screen with another scaling the edge is another one
        assert_eq!(at(1.0, 1, true), (1, 1));
        assert_eq!(at(1.0, 9, true), (1, 1));
        assert_eq!(asked.get(), 3);
    }
}
