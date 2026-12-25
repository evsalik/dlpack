// Changed copy of GPUI's file (Apache-2.0): the clock waits for the screen's vertical blank, DwmFlush only when no screen is found. See ../CHANGES.md.
use std::{
    cell::{Cell, RefCell},
    sync::LazyLock,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use gpui::FrameRequestSource;
use gpui_util::ResultExt;
use windows::Win32::{
    Foundation::HWND,
    Graphics::{
        Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo},
        Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput},
    },
    System::Performance::QueryPerformanceFrequency,
};

static QPC_TICKS_PER_SECOND: LazyLock<u64> = LazyLock::new(|| {
    let mut frequency = 0;
    // SAFETY: The output pointer is valid for the duration of the call.
    if unsafe { QueryPerformanceFrequency(&mut frequency) }.is_err() {
        return 0;
    }
    frequency.try_into().unwrap_or_default()
});

const VSYNC_INTERVAL_THRESHOLD: Duration = Duration::from_millis(1);
const DEFAULT_VSYNC_INTERVAL: Duration = Duration::from_micros(16_666); // ~60Hz
const OUTPUT_RETRY_INTERVAL: Duration = Duration::from_secs(1);

pub(crate) struct VSyncProvider {
    interval: Duration,
    f: Box<dyn Fn() -> bool>,
}

impl VSyncProvider {
    pub(crate) fn new() -> Self {
        let interval = get_dwm_interval()
            .context("Failed to get DWM interval")
            .log_err()
            .unwrap_or(DEFAULT_VSYNC_INTERVAL);
        // A window that presents through DirectComposition makes DwmFlush return at
        // uneven moments. Two frames then land in one refresh and the first is
        // replaced before it was shown. The display's own vertical blank is even.
        let output = RefCell::new(first_output());
        let looked_at = Cell::new(Instant::now());
        let f = Box::new(move || {
            if output.borrow().is_none() && looked_at.get().elapsed() >= OUTPUT_RETRY_INTERVAL {
                looked_at.set(Instant::now());
                output.replace(first_output());
            }
            let waited = output
                .borrow()
                .as_ref()
                // SAFETY: The output is a live COM object owned by this thread.
                .map(|output| unsafe { output.WaitForVBlank() }.is_ok());
            match waited {
                Some(true) => true,
                Some(false) => {
                    // The display went away or changed. Look for one again later.
                    output.replace(None);
                    looked_at.set(Instant::now());
                    unsafe { DwmFlush().is_ok() }
                }
                None => unsafe { DwmFlush().is_ok() },
            }
        });
        Self { interval, f }
    }

    pub(crate) fn wait_for_vsync(&self) -> FrameRequestSource {
        let vsync_start = Instant::now();
        let wait_succeeded = (self.f)();
        let elapsed = vsync_start.elapsed();
        // DwmFlush and DCompositionWaitForCompositorClock returns very early
        // instead of waiting until vblank when the monitor goes to sleep or is
        // unplugged (nothing to present due to desktop occlusion). We use 1ms as
        // a threshold for the duration of the wait functions and fallback to
        // Sleep() if it returns before that. This could happen during normal
        // operation for the first call after the vsync thread becomes non-idle,
        // but it shouldn't happen often.
        if !wait_succeeded || elapsed < VSYNC_INTERVAL_THRESHOLD {
            log::trace!("VSyncProvider::wait_for_vsync() took less time than expected");
            std::thread::sleep(self.interval);
            FrameRequestSource::LocalSchedule
        } else {
            FrameRequestSource::NativeCallback
        }
    }
}

/// The first display that an adapter drives, if there is one.
fn first_output() -> Option<IDXGIOutput> {
    // SAFETY: Creating a factory and enumerating it have no preconditions.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    (0..)
        .map_while(|adapter| unsafe { factory.EnumAdapters1(adapter) }.ok())
        .find_map(|adapter| unsafe { adapter.EnumOutputs(0) }.ok())
}

fn get_dwm_interval() -> Result<Duration> {
    let mut timing_info = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut timing_info) }?;
    Ok(refresh_interval(&timing_info, *QPC_TICKS_PER_SECOND))
}

fn refresh_interval(timing: &DWM_TIMING_INFO, frequency: u64) -> Duration {
    // DWM has reported a qpcRefreshPeriod of 60 ticks. In that case use the
    // refresh rate in frames per second, inverted to seconds per frame.
    retrieve_duration(timing.qpcRefreshPeriod, frequency)
        .or_else(|| {
            retrieve_duration(
                timing.rateRefresh.uiDenominator.into(),
                timing.rateRefresh.uiNumerator.into(),
            )
        })
        .unwrap_or(DEFAULT_VSYNC_INTERVAL)
}

fn retrieve_duration(counts: u64, ticks_per_second: u64) -> Option<Duration> {
    if counts > ticks_per_second {
        return None;
    }

    // Scale before dividing. The frequency may be below one MHz or fractional
    // in MHz. Reject implausible intervals before narrowing or sleeping.
    let micros = (u128::from(counts) * 1_000_000).checked_div(ticks_per_second.into())?;
    (micros >= VSYNC_INTERVAL_THRESHOLD.as_micros()).then(|| Duration::from_micros(micros as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(period: u64, numerator: u32, denominator: u32) -> DWM_TIMING_INFO {
        let mut timing = DWM_TIMING_INFO {
            qpcRefreshPeriod: period,
            ..Default::default()
        };
        timing.rateRefresh.uiNumerator = numerator;
        timing.rateRefresh.uiDenominator = denominator;
        timing
    }

    #[test]
    fn qpc_frequency_need_not_be_a_whole_number_of_mhz() {
        assert_eq!(
            refresh_interval(&timing(240_000, 120, 1), 14_400_000),
            Duration::from_micros(16_666)
        );
    }

    #[test]
    fn implausible_qpc_period_uses_the_fractional_refresh_rate() {
        for period in [60, 10_000_001] {
            assert_eq!(
                refresh_interval(&timing(period, 60_000, 1001), 10_000_000),
                Duration::from_micros(16_683)
            );
        }
    }

    #[test]
    fn one_second_is_valid_but_missing_timing_uses_the_default() {
        assert_eq!(
            refresh_interval(&timing(10_000_000, 0, 0), 10_000_000),
            Duration::from_secs(1)
        );
        assert_eq!(
            refresh_interval(&timing(0, 0, 0), 0),
            DEFAULT_VSYNC_INTERVAL
        );
    }

    #[test]
    fn successful_compositor_wait_reports_native_callback() {
        let provider = VSyncProvider {
            interval: Duration::ZERO,
            f: Box::new(|| {
                std::thread::sleep(VSYNC_INTERVAL_THRESHOLD * 2);
                true
            }),
        };

        assert_eq!(
            provider.wait_for_vsync(),
            FrameRequestSource::NativeCallback
        );
    }

    #[test]
    fn failed_compositor_wait_reports_local_schedule_even_after_threshold() {
        let provider = VSyncProvider {
            interval: Duration::ZERO,
            f: Box::new(|| {
                std::thread::sleep(VSYNC_INTERVAL_THRESHOLD * 2);
                false
            }),
        };

        assert_eq!(provider.wait_for_vsync(), FrameRequestSource::LocalSchedule);
    }
}
