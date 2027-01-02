//! The screens of this PC: the largest picture each of them can show, so that the window can say when a size
//! of one's own is larger than all of them.

/// For every display attached to the desktop the largest mode it offers, width and height. Empty where that
/// is not known: away from Windows.
/// A build for tests can be told them: DLP_SCREENS="2560x1440 1920x1080".
pub fn screens() -> Vec<(u32, u32)> {
    #[cfg(feature = "test-server")]
    if let Some(text) = std::env::var_os("DLP_SCREENS") {
        return told(&text.to_string_lossy());
    }
    attached()
}

/// The largest of a display's modes, by width times height. None for none.
#[cfg_attr(not(windows), allow(dead_code))]
fn largest(modes: impl IntoIterator<Item = (u32, u32)>) -> Option<(u32, u32)> {
    let points = |&(width, height): &(u32, u32)| u64::from(width) * u64::from(height);
    modes.into_iter().max_by_key(points)
}

/// What DLP_SCREENS says: "2560x1440 1920x1080". What is no size is passed over.
#[cfg(any(test, feature = "test-server"))]
fn told(text: &str) -> Vec<(u32, u32)> {
    let size = |word: &str| {
        let (width, height) = word.split_once('x')?;
        let side = |n: &str| n.parse().ok().filter(|n| *n > 0);
        Some((side(width)?, side(height)?))
    };
    text.split_whitespace().filter_map(size).collect()
}

/// Windows lists the modes that the graphics driver adds of its own (NVIDIA DSR, AMD VSR) like any other.
#[cfg(windows)]
fn attached() -> Vec<(u32, u32)> {
    use windows::Win32::Graphics::Gdi::{
        DEVMODEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, ENUM_DISPLAY_SETTINGS_MODE,
        EnumDisplayDevicesW, EnumDisplaySettingsW,
    };
    use windows::core::PCWSTR;
    let mut found = Vec::new();
    for index in 0.. {
        let mut display = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: `display` says its own size and lives for the whole call.
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut display, 0) }.as_bool() {
            break;
        }
        if !display.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
            continue;
        }
        let name = PCWSTR(display.DeviceName.as_ptr());
        let modes = (0..).map_while(|number| {
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            // SAFETY: `name` ends in NUL, and it and `mode`, which says its own size, outlive the call.
            let there = unsafe { EnumDisplaySettingsW(name, ENUM_DISPLAY_SETTINGS_MODE(number), &mut mode) };
            there.as_bool().then_some((mode.dmPelsWidth, mode.dmPelsHeight))
        });
        found.extend(largest(modes));
    }
    found
}

#[cfg(not(windows))]
fn attached() -> Vec<(u32, u32)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_mode_of_a_display() {
        let modes = [(1920, 1080), (3840, 2160), (2560, 1440), (640, 480)];
        assert_eq!(largest(modes), Some((3840, 2160)));
        // by the number of points, not by the width
        assert_eq!(largest([(2560, 1080), (1920, 1600)]), Some((1920, 1600)));
        assert_eq!(largest([]), None);
    }

    #[test]
    fn screens_as_a_test_tells_them() {
        assert_eq!(told("2560x1440 1920x1080"), [(2560, 1440), (1920, 1080)]);
        assert_eq!(
            told(" big 2560x 0x1080 -1x5 1920x1080x2 x 1280x720 "),
            [(1280, 720)]
        );
        assert_eq!(told(""), []);
    }
}
