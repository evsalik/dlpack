//! The window's move may begin some way after its press: the name in the title bar waits for 4 px, and the app may
//! be busy. Then the window has to come back under the pointer first (GPUI's copy, `window_drag.rs`).
#![cfg(windows)]

use std::ffi::c_void;
use std::ptr::null;

use gpui_platform_windows::bring_along;

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        more: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *const c_void,
    ) -> isize;
    fn GetWindowRect(window: isize, rect: *mut [i32; 4]) -> i32;
    fn DestroyWindow(window: isize) -> i32;
}

const WS_POPUP: u32 = 0x8000_0000;

fn place(window: isize) -> [i32; 4] {
    let mut rect = [0; 4];
    // SAFETY: the rectangle is four whole numbers, left, top, right, bottom
    assert_ne!(unsafe { GetWindowRect(window, &mut rect) }, 0);
    rect
}

#[test]
fn the_pressed_place_is_under_the_pointer_again() {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: a class Windows brings along, and a window that is never shown
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            WS_POPUP,
            300,
            200,
            560,
            180,
            0,
            0,
            0,
            null(),
        )
    };
    assert_ne!(window, 0);
    // pressed at 360, 215 and pulled to the right and up, then to the left and down
    bring_along(window, (360, 215), (381, 204)).unwrap();
    assert_eq!(place(window), [321, 189, 881, 369]);
    bring_along(window, (381, 204), (340, 300)).unwrap();
    assert_eq!(place(window), [280, 285, 840, 465]);
    // the pointer has not gone anywhere: neither has the window
    bring_along(window, (340, 300), (340, 300)).unwrap();
    assert_eq!(place(window), [280, 285, 840, 465]);
    // SAFETY: the window made above
    unsafe { DestroyWindow(window) };
    assert!(bring_along(window, (0, 0), (5, 5)).is_err());
}
