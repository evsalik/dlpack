//! The local time, for the backup folder's name and the log.

/// Year, month, day, hour, minute, second.
#[cfg(windows)]
pub fn now() -> [u32; 6] {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut t = SystemTime::default();
    // SAFETY: the pointer is to a SYSTEMTIME-sized value that lives for the whole call.
    unsafe { GetLocalTime(&mut t) };
    [t.year, t.month, t.day, t.hour, t.minute, t.second].map(u32::from)
}

/// Year, month, day, hour, minute, second. (UTC: only the tests run anywhere but Windows.)
#[cfg(not(windows))]
pub fn now() -> [u32; 6] {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rest) = (secs / 86400, secs % 86400);
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    [
        year as u32,
        month as u32,
        day as u32,
        (rest / 3600) as u32,
        (rest / 60 % 60) as u32,
        (rest % 60) as u32,
    ]
}

/// "yyyy-MM-dd_HH-mm-ss"
pub fn stamp() -> String {
    let [y, mo, d, h, mi, s] = now();
    format!("{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}")
}

/// "yyyy-MM-dd HH:mm:ss"
pub fn log_time() -> String {
    let [y, mo, d, h, mi, s] = now();
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}
