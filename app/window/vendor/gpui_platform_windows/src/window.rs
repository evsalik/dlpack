// Changed copy of GPUI's file (Apache-2.0): its tests are not copied. See ../CHANGES.md.
#![deny(unsafe_op_in_unsafe_fn)]

mod direct_manipulation;
mod events;
mod registry;

use std::{
    cell::{Cell, RefCell},
    num::{NonZeroIsize, NonZeroU32},
    path::PathBuf,
    rc::{Rc, Weak},
    str::FromStr,
    sync::{
        Arc, Once,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result};
use futures::channel::oneshot::Receiver;
use gpui_util::ResultExt;
use raw_window_handle as rwh;
use smallvec::SmallVec;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        Graphics::Gdi::*,
        System::{
            Com::*, Diagnostics::Debug::MessageBeep, LibraryLoader::*, Ole::*, SystemServices::*,
        },
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

use crate::clipboard::{DropFiles, with_file_names};
use crate::display::{
    WindowsDisplay, available_monitors, get_monitor_info, get_scale_factor_for_monitor,
};
use crate::graphics::{GraphicsRenderer, WindowGraphics};
use crate::keyboard::{current_capslock, current_modifiers};
use crate::messages::{
    WM_GPUI_SHOW_WINDOW_MENU, WM_GPUI_START_EXTERNAL_DRAG, WM_GPUI_START_WINDOW_DRAG,
};
use crate::platform::WindowsPlatformInner;
use crate::system_settings::WindowsSystemSettings;
use crate::util::{
    configure_dwm_dark_mode, get_window_long, logical_point, set_window_long, windows_build_number,
};
use crate::window::direct_manipulation::DirectManipulationHandler;
use gpui::*;

pub(crate) use registry::WindowRegistry;

/// Shared by the windows of one platform, independent of the current GPU session.
pub(crate) struct WindowResources {
    registry: Rc<WindowRegistry>,
    platform: Weak<WindowsPlatformInner>,
    executor: ForegroundExecutor,
    platform_window_handle: HWND,
    validation_number: usize,
    icon: HICON,
    drop_target_helper: IDropTargetHelper,
    windows_build_number: u32,
    draw_coordinator: DrawCoordinator,
}

impl WindowResources {
    pub(crate) fn new(
        platform: &Rc<WindowsPlatformInner>,
        executor: ForegroundExecutor,
        platform_window_handle: HWND,
        validation_number: usize,
        registry: Rc<WindowRegistry>,
        icon: HICON,
    ) -> Result<Rc<Self>> {
        // SAFETY: The platform initialized OLE on this UI thread before creating windows.
        let drop_target_helper = unsafe {
            CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)
                .context("Error creating drop target helper.")?
        };
        Ok(Rc::new(Self {
            platform: Rc::downgrade(platform),
            executor,
            platform_window_handle,
            validation_number,
            registry,
            icon,
            drop_target_helper,
            windows_build_number: windows_build_number(),
            draw_coordinator: DrawCoordinator::new(),
        }))
    }
}

/// Coordinates window draws on the UI thread. While window A is drawing,
/// a re-entrant paint request for window B must be deferred.
struct DrawCoordinator {
    /// Whether some window is currently inside `draw_window`. Win32 can
    /// re-enter the window procedure while a draw is in progress (e.g.
    /// cross-thread `SendMessage` dispatch during message pumping, or modal
    /// message loops entered by COM calls), and drawing re-entrantly would
    /// nest GPUI draws. Nested draws are wasted work whose output is
    /// immediately redrawn, so we defer them instead.
    drawing: Cell<bool>,
}

impl DrawCoordinator {
    fn new() -> Self {
        Self {
            drawing: Cell::new(false),
        }
    }

    fn try_begin_draw(&self) -> Option<DrawWindowGuard<'_>> {
        // This only covers the `draw_window` span (which extends past the GPUI
        // draw, through presentation and IME updates). Requests that arrive
        // re-entrantly during GPUI-initiated draws (e.g. key dispatch or
        // opening a window draws synchronously) are deferred by GPUI's
        // `on_request_frame` callback itself, which no-ops in that case.
        if self.drawing.get() {
            None
        } else {
            self.drawing.set(true);
            Some(DrawWindowGuard { coordinator: self })
        }
    }
}

struct DrawWindowGuard<'a> {
    coordinator: &'a DrawCoordinator,
}

impl Drop for DrawWindowGuard<'_> {
    fn drop(&mut self) {
        self.coordinator.drawing.set(false);
    }
}

struct WindowsWindow {
    inner: Rc<WindowsWindowInner>,
}

impl std::ops::Deref for WindowsWindow {
    type Target = WindowsWindowInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

struct WindowsWindowState {
    frame: Cell<Bounds<DevicePixels>>,
    client_size: Cell<Size<DevicePixels>>,
    min_size: Option<Size<Pixels>>,
    restore: Cell<Option<Restore>>,
    border_offset: WindowBorderOffset,
    window_theme: RefCell<Option<Owned<HTHEME>>>,
    appearance: Cell<WindowAppearance>,
    background_appearance: Cell<WindowBackgroundAppearance>,
    scale_factor: Cell<f32>,
    restore_from_minimized: Cell<Option<Box<dyn FnMut(RequestFrameOptions)>>>,

    callbacks: Callbacks,
    frame_signal: Arc<PlatformFrameSignal>,
    /// Set when GPUI wants a frame. The vsync worker clears it when it
    /// invalidates the window.
    frame_requested: Arc<AtomicBool>,
    input_handler: Cell<Option<PlatformInputHandler>>,
    ime_enabled: Cell<bool>,
    pending_surrogate: Cell<Option<u16>>,
    last_reported_modifiers: Cell<Option<Modifiers>>,
    last_reported_capslock: Cell<Option<Capslock>>,
    hovered: Cell<bool>,
    mouse_tracking: Cell<bool>,
    last_visibility: Cell<Option<WindowVisibility>>,
    direct_manipulation: DirectManipulationHandler,

    renderer: RefCell<GraphicsRenderer>,
    /// Set when the next `draw_window` call must be treated as a forced
    /// render. Used after a GPU device-lost recovery, where the next frame
    /// must both re-enable drawing (via `mark_drawable`) and bypass the GPUI
    /// view cache (which would otherwise replay stale atlas tile references
    /// from the previous frame),
    /// and when a forced render was requested while another draw was in
    /// progress and had to be deferred.
    force_render_pending: Cell<bool>,

    click_state: ClickState,
    /// Where the left button went down, in screen pixels, until a move of the window begins with it.
    left_press: Cell<Option<(i32, i32)>>,
    /// Windows owns the cursor on resize borders until the next WM_SETCURSOR.
    resizing_cursor: Cell<bool>,
    caption_button_press: Cell<CaptionButtonPress>,
    pending_caption_cancel: Cell<Option<Task<()>>>,

    display: Cell<WindowsDisplay>,
    /// An explicit placement or a restore is already sized for the destination.
    /// WM_DPICHANGED must only adjust its invisible borders, not scale it again.
    pending_dpi_change_frame: Cell<Option<Bounds<DevicePixels>>>,
    pending_show: Cell<Option<SHOW_WINDOW_CMD>>,
    hwnd: HWND,
    a11y: A11yState,
    mouse_position: Cell<Point<Pixels>>,
    /// The `CF_HDROP` data of a drag that `start_external_drag` accepted, waiting for
    /// `WM_GPUI_START_EXTERNAL_DRAG` to start the OS drag outside of GPUI's update.
    pending_external_drag: RefCell<Option<Owned<HGLOBAL>>>,
}

pub(crate) enum Activation {
    Application,
    Window,
}

pub(crate) struct WindowsWindowInner {
    hwnd: HWND,
    resources: Rc<WindowResources>,
    destroyed: Cell<bool>,
    pub(crate) dialog_owner: Rc<crate::dialog::DialogOwner>,
    state: WindowsWindowState,
    system_settings: WindowsSystemSettings,
    pub(crate) handle: AnyWindowHandle,
    hide_title_bar: bool,
    is_movable: bool,
    is_resizable: bool,
    is_minimizable: bool,
    modal_owner: Option<HWND>,
}

impl WindowsWindowState {
    fn new(
        hwnd: HWND,
        graphics: &WindowGraphics,
        restore: Option<Restore>,
        display: WindowsDisplay,
        min_size: Option<Size<Pixels>>,
        appearance: WindowAppearance,
        border_offset: WindowBorderOffset,
    ) -> Result<Self> {
        let scale_factor = {
            let monitor_dpi = unsafe { GetDpiForWindow(hwnd) } as f32;
            monitor_dpi / USER_DEFAULT_SCREEN_DPI as f32
        };
        let restore_from_minimized = None;
        let renderer = graphics.create_renderer(hwnd)?;
        let callbacks = Callbacks::default();
        let input_handler = None;
        let pending_surrogate = None;
        let last_reported_modifiers = None;
        let last_reported_capslock = None;
        let hovered = false;
        let click_state = ClickState::new();
        let caption_button_press = CaptionButtonPress::default();

        let direct_manipulation = DirectManipulationHandler::new(hwnd, scale_factor)
            .context("initializing Direct Manipulation")?;

        Ok(Self {
            frame: Cell::default(),
            client_size: Cell::default(),
            restore: Cell::new(restore),
            border_offset,
            window_theme: RefCell::new(None),
            appearance: Cell::new(appearance),
            background_appearance: Cell::new(WindowBackgroundAppearance::Opaque),
            scale_factor: Cell::new(scale_factor),
            restore_from_minimized: Cell::new(restore_from_minimized),
            min_size,
            callbacks,
            frame_signal: Arc::new(PlatformFrameSignal::new()),
            frame_requested: Arc::new(AtomicBool::new(false)),
            input_handler: Cell::new(input_handler),
            ime_enabled: Cell::new(true),
            pending_surrogate: Cell::new(pending_surrogate),
            last_reported_modifiers: Cell::new(last_reported_modifiers),
            last_reported_capslock: Cell::new(last_reported_capslock),
            hovered: Cell::new(hovered),
            mouse_tracking: Cell::new(false),
            last_visibility: Cell::new(None),
            renderer: RefCell::new(renderer),
            force_render_pending: Cell::new(false),
            click_state,
            left_press: Cell::new(None),
            resizing_cursor: Cell::new(false),
            caption_button_press: Cell::new(caption_button_press),
            pending_caption_cancel: Cell::new(None),
            display: Cell::new(display),
            pending_dpi_change_frame: Cell::new(None),
            pending_show: Cell::new(None),
            hwnd,
            direct_manipulation,
            a11y: A11yState::default(),
            mouse_position: Cell::new(Point::default()),
            pending_external_drag: RefCell::new(None),
        })
    }

    #[inline]
    fn is_fullscreen(&self) -> bool {
        matches!(self.restore.get(), Some(Restore::Fullscreen { .. }))
    }

    fn is_maximized(&self) -> bool {
        !self.is_fullscreen() && unsafe { IsZoomed(self.hwnd) }.as_bool()
    }

    fn bounds(&self) -> Bounds<Pixels> {
        self.frame.get().to_pixels(self.scale_factor.get())
    }

    fn window_rect_for_frame(&self, frame: Bounds<DevicePixels>) -> RECT {
        self.border_offset
            .window_rect_for_frame(frame, visible_frame_thickness(self.hwnd).unwrap_or(1))
    }

    fn place_rect(&self, rect: RECT, flags: SET_WINDOW_POS_FLAGS) -> Result<()> {
        // SAFETY: This task runs on the owner thread of the live HWND.
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOZORDER | SWP_NOACTIVATE | flags,
            )
        }
        .context("unable to set window bounds")
    }

    fn place_frame(&self, frame: Bounds<DevicePixels>, flags: SET_WINDOW_POS_FLAGS) {
        self.pending_dpi_change_frame.set(Some(frame));
        self.place_rect(self.window_rect_for_frame(frame), flags)
            .log_err();
        self.pending_dpi_change_frame.set(None);
    }

    fn place_maximized(&self, monitor: HMONITOR) -> Result<()> {
        // Windows doesn't always adjust the maximized overhang after a DPI change.
        let work = get_monitor_info(monitor)?.monitorInfo.rcWork;
        let (border, _, _, _) = self.border_offset.sides();
        self.place_rect(
            screen_rect(rect_bounds(work).dilate(DevicePixels(border))),
            SWP_FRAMECHANGED,
        )
    }

    fn sync_geometry(&self) -> Option<Size<DevicePixels>> {
        // SAFETY: This window's HWND is live on the UI thread.
        if unsafe { IsIconic(self.hwnd) }.as_bool() {
            return None;
        }
        // WM_MOVE can precede WM_SIZE. Capture the last windowed frame before
        // either message replaces it, in case the native placement uses another DPI.
        self.update_restore_frame();
        if let Some(frame) = self.measure_frame().log_err() {
            self.frame.set(frame);
        }
        let mut client = RECT::default();
        // SAFETY: The HWND is live and client is a writable RECT.
        unsafe { GetClientRect(self.hwnd, &mut client) }.log_err()?;
        let size = size(DevicePixels(client.right), DevicePixels(client.bottom));
        self.client_size.set(size);
        Some(size)
    }

    /// Windows 10 reports a hidden window's whole window rect as its visible
    /// frame, so derive the frame from the window's style until it is shown.
    fn measure_frame(&self) -> Result<Bounds<DevicePixels>> {
        // SAFETY: The HWND is live on its UI thread.
        if unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            return visible_frame_rect(self.hwnd).map(rect_bounds);
        }
        let mut rect = RECT::default();
        // SAFETY: The HWND is live on its UI thread and rect is writable.
        unsafe { GetWindowRect(self.hwnd, &mut rect) }?;
        Ok(if self.is_fullscreen() {
            rect_bounds(rect)
        } else if self.is_maximized() {
            let (border, _, _, _) = self.border_offset.sides();
            rect_bounds(rect).dilate(DevicePixels(-border))
        } else {
            self.border_offset
                .frame_for_window_rect(rect, visible_frame_thickness(self.hwnd).unwrap_or(1))
        })
    }

    /// A frame-only change sends neither WM_MOVE nor WM_SIZE. Compare against
    /// what those messages already reported during the native placement.
    fn sync_after_placement(&self) {
        let reported = self.frame.get();
        self.sync_geometry();
        if self.frame.get() != reported {
            self.notify_moved();
        }
    }

    fn notify_moved(&self) {
        if let Some(mut callback) = self.callbacks.moved.take() {
            callback();
            self.callbacks.moved.set(Some(callback));
        }
    }

    fn placement(&self) -> Result<WINDOWPLACEMENT> {
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: The window is alive and placement has the required length.
        unsafe { GetWindowPlacement(self.hwnd, &mut placement) }
            .context("failed to get window placement")?;
        Ok(placement)
    }

    fn normal_placement(&self) -> Option<RestoreFrame> {
        let rect = self.placement().log_err()?.rcNormalPosition;
        let style = WINDOW_EX_STYLE(get_window_long(self.hwnd, GWL_EXSTYLE) as _);
        let monitors = available_monitors().into_iter().filter_map(|monitor| {
            Some((monitor, get_monitor_info(monitor).log_err()?.monitorInfo))
        });
        let (monitor, rect) =
            WorkspaceOffset::resolve(rect, style, self.display.get().handle, monitors, |screen| {
                // SAFETY: The translated rectangle is valid for this call.
                unsafe { MonitorFromRect(screen, MONITOR_DEFAULTTONEAREST) }
            })?;
        // Keep the frame measured on the restore monitor when this HWND's borders
        // have been recomputed for a different DPI.
        let capture_scale = get_scale_factor_for_monitor(monitor).log_err()?;
        if capture_scale != self.scale_factor.get() {
            return None;
        }
        Some(RestoreFrame {
            bounds: self
                .border_offset
                .frame_for_window_rect(rect, visible_frame_thickness(self.hwnd).unwrap_or(1)),
            monitor,
            capture_scale,
        })
    }

    fn restore_frame(&self) -> RestoreFrame {
        match self.restore.get() {
            // After a drag to the top of the screen maximizes the window, Windows
            // corrects the restore position without sending WM_MOVE or WM_SIZE.
            Some(Restore::Maximized(frame)) => self.normal_placement().unwrap_or(frame),
            Some(Restore::Fullscreen { frame, .. }) => frame,
            None => {
                let display = self.display.get();
                RestoreFrame {
                    bounds: self.frame.get(),
                    monitor: display.handle,
                    capture_scale: display.scale_factor(),
                }
            }
        }
    }

    fn update_restore_frame(&self) {
        if self.is_fullscreen() {
            return;
        }
        if self.is_maximized() {
            let frame = self
                .normal_placement()
                .unwrap_or_else(|| self.restore_frame());
            self.restore.set(Some(Restore::Maximized(frame)));
        } else if let Some(Restore::Maximized(restore)) = self.restore.take() {
            // WM_MOVE can precede WM_DPICHANGED and hasn't updated `display` yet.
            // SAFETY: This is the live HWND being restored on its owner thread.
            let monitor = unsafe { MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONULL) };
            if monitor == restore.monitor && restore.scale_factor() != self.scale_factor.get() {
                self.pending_dpi_change_frame.set(Some(restore.bounds));
            }
        }
    }

    fn window_bounds(&self) -> WindowBounds {
        match self.restore.get() {
            Some(Restore::Fullscreen { frame, .. }) => WindowBounds::Fullscreen(frame.logical()),
            Some(Restore::Maximized(_)) => WindowBounds::Maximized(self.restore_frame().logical()),
            None => WindowBounds::Windowed(self.bounds()),
        }
    }

    /// get the logical size of the app's drawable area.
    ///
    /// Currently, GPUI uses the logical size of the app to handle mouse interactions (such as
    /// whether the mouse collides with other elements of GPUI).
    fn content_size(&self) -> Size<Pixels> {
        self.client_size.get().to_pixels(self.scale_factor.get())
    }
}

impl WindowsWindowInner {
    pub(crate) fn apply_appearance(&self, appearance: WindowAppearance) {
        if self.state.appearance.replace(appearance) == appearance {
            return;
        }
        configure_dwm_dark_mode(self.hwnd, appearance, self.resources.windows_build_number);
        if let Some(mut callback) = self.state.callbacks.appearance_changed.take() {
            callback();
            self.state.callbacks.appearance_changed.set(Some(callback));
        }
    }

    pub(crate) fn is_hovered(&self) -> bool {
        self.state.hovered.get()
    }

    #[cfg(test)]
    pub(crate) fn hold_accessibility_adapter(&self) -> impl Drop + '_ {
        let a11y = &self.state.a11y;
        let adapter = a11y.adapter.borrow_mut();
        gpui_util::defer(move || {
            drop(adapter);
            a11y.flush_pending_focus();
        })
    }

    pub(crate) fn apply_cursor(&self, cursor: Option<HCURSOR>) -> bool {
        // SAFETY: The window and the shared system cursor belong to the live UI thread.
        unsafe {
            if self.state.resizing_cursor.get() || !IsWindowEnabled(self.hwnd).as_bool() {
                return false;
            }
            SetCursor(cursor);
        }
        true
    }

    fn wake_vsync_if_shown(&self) {
        if !self.destroyed.get()
            && is_shown_and_not_minimized(self.hwnd)
            && let Some(platform) = self.resources.platform.upgrade()
        {
            platform.wake_vsync();
        }
    }

    /// Asks the vsync worker to invalidate the window at the next vsync. A
    /// window that can't be presented keeps the request until it can.
    fn request_vsync_frame(&self) {
        if !self.state.frame_requested.swap(true, Ordering::AcqRel) {
            self.wake_vsync_if_shown();
        }
    }

    fn unregister(&self) {
        self.resources.registry.remove(self.hwnd);
    }

    /// Whether the window is being presented: shown and not minimized. Windows
    /// has no notification for a window fully covered by other windows, so
    /// that case reports `Visible`.
    fn visibility(&self) -> WindowVisibility {
        if is_window_presentable(self.hwnd) {
            WindowVisibility::Visible
        } else {
            WindowVisibility::Hidden
        }
    }

    fn new(context: &mut WindowCreateContext, hwnd: HWND) -> Result<Rc<Self>> {
        let state = WindowsWindowState::new(
            hwnd,
            &context.graphics,
            context.restore,
            context.display,
            context.min_size,
            context.appearance,
            context.border_offset.clone(),
        )?;

        Ok(Rc::new(Self {
            hwnd,
            resources: context.resources.clone(),
            destroyed: Cell::new(false),
            dialog_owner: crate::dialog::DialogOwner::new(hwnd),
            state,
            handle: context.handle,
            hide_title_bar: context.hide_title_bar,
            is_movable: context.is_movable,
            is_resizable: context.is_resizable,
            is_minimizable: context.is_minimizable,
            system_settings: WindowsSystemSettings::new(),
            modal_owner: context.modal_owner,
        }))
    }

    /// Places the still-hidden window so its visible frame covers `frame`.
    ///
    /// DWM can only measure the border once the HWND exists. With a hidden
    /// title bar, `reserve_top` keeps the visible top border above the client
    /// area, as a system title bar would.
    fn place_requested_frame(&self, frame: Bounds<DevicePixels>, reserve_top: bool) -> Result<()> {
        let thickness = visible_frame_thickness(self.hwnd).unwrap_or(1);
        let previous_top = self.state.border_offset.top_offset.get();
        if reserve_top {
            self.state.border_offset.set_top(thickness);
        }
        if self.state.is_fullscreen() {
            return Ok(());
        }
        let rect = self
            .state
            .border_offset
            .window_rect_for_frame(frame, thickness);
        let mut placement = self.state.placement()?;
        let style = WINDOW_EX_STYLE(get_window_long(self.hwnd, GWL_EXSTYLE) as _);
        let info = get_monitor_info(self.state.display.get().handle)?;
        let rect = WorkspaceOffset::new(style, &info.monitorInfo).to_workspace(rect);
        if placement.rcNormalPosition != rect {
            placement.rcNormalPosition = rect;
            placement.showCmd = SW_HIDE.0 as u32;
            // SAFETY: This placement belongs to the still-hidden window being created.
            if let Err(error) = unsafe { SetWindowPlacement(self.hwnd, &placement) } {
                self.state.border_offset.set_top(previous_top);
                return Err(error.into());
            }
        }
        // The window rect can stay the same while the client area moves below a
        // reserved top border, so recompute the client area explicitly.
        if self.state.border_offset.top_offset.get() != previous_top {
            events::notify_frame_changed(self.hwnd);
        }
        Ok(())
    }

    fn request_window_drag(&self, hit: u32) {
        // SAFETY: Post only integer values. The modal move/resize loop must
        // start after GPUI has finished dispatching the current mouse press.
        unsafe {
            PostMessageW(
                Some(self.hwnd),
                WM_GPUI_START_WINDOW_DRAG,
                WPARAM(self.resources.validation_number),
                LPARAM(hit as isize),
            )
        }
        .log_err();
    }

    fn request_window_menu(&self, screen_position: LPARAM) {
        // TrackPopupMenu pumps messages. Start it outside the GPUI update that requested it.
        // SAFETY: The message carries only the window token and signed screen coordinates.
        unsafe {
            PostMessageW(
                Some(self.hwnd),
                WM_GPUI_SHOW_WINDOW_MENU,
                WPARAM(self.resources.validation_number),
                screen_position,
            )
        }
        .log_err();
    }

    fn toggle_maximize(&self) {
        let command = if self.state.is_maximized() {
            SW_NORMAL
        } else {
            SW_MAXIMIZE
        };
        // SAFETY: The caller owns the live window and the command takes no pointers.
        unsafe { ShowWindowAsync(self.hwnd, command).ok().log_err() };
    }

    fn toggle_fullscreen(self: &Rc<Self>) {
        let this = self.clone();
        self.resources
            .executor
            .spawn(async move {
                if this.destroyed.get() {
                    return;
                }
                let style = WINDOW_STYLE(get_window_long(this.hwnd, GWL_STYLE) as _);
                let display = this.state.display.get();
                if let Some(Restore::Fullscreen {
                    style: windowed,
                    frame,
                }) = this.state.restore.get()
                {
                    this.state.restore.set(None);
                    set_non_rude_hwnd(this.hwnd, true);
                    let style = (style & !WINDOWED_STYLE) | windowed;
                    // SAFETY: This task runs on the owning thread of the live window.
                    unsafe { set_window_long(this.hwnd, GWL_STYLE, style.0 as isize) };
                    // DPI or settings changes in fullscreen can have measured a frameless style.
                    // SAFETY: The HWND now has its restored style on the owner thread.
                    let dpi = unsafe { GetDpiForWindow(this.hwnd) };
                    this.state
                        .border_offset
                        .update(this.hwnd, dpi, this.hide_title_bar)
                        .log_err();
                    if this.state.is_maximized() {
                        this.state.restore.set(Some(Restore::Maximized(frame)));
                        this.state.place_maximized(display.handle).log_err();
                    } else {
                        this.state.place_frame(frame.bounds, SWP_FRAMECHANGED);
                    }
                } else {
                    let frame = this.state.restore_frame();
                    this.state.restore.set(Some(Restore::Fullscreen {
                        style: style & WINDOWED_STYLE,
                        frame,
                    }));
                    set_non_rude_hwnd(this.hwnd, false);
                    // SAFETY: This task runs on the owning thread of the live window.
                    unsafe {
                        set_window_long(this.hwnd, GWL_STYLE, (style & !FRAME_STYLE).0 as isize)
                    };
                    this.state
                        .place_rect(screen_rect(display.physical_bounds()), SWP_FRAMECHANGED)
                        .log_err();
                }
                this.state.sync_after_placement();
            })
            .detach();
    }

    fn is_registered(&self) -> bool {
        !self.destroyed.get()
            && self
                .resources
                .registry
                .get(self.hwnd)
                .is_some_and(|window| std::ptr::eq(window.as_ref(), self))
    }

    fn is_popup(&self) -> bool {
        WINDOW_EX_STYLE(get_window_long(self.hwnd, GWL_EXSTYLE) as u32).contains(WS_EX_TOOLWINDOW)
    }

    fn can_activate(&self) -> bool {
        // SAFETY: Both queries inspect the registered HWND on the UI thread.
        self.is_registered()
            && unsafe {
                IsWindowVisible(self.hwnd).as_bool() && IsWindowEnabled(self.hwnd).as_bool()
            }
    }

    pub(crate) fn activate(self: &Rc<Self>, activation: Activation) {
        let this = self.clone();
        self.resources
            .executor
            .spawn(async move {
                match activation {
                    Activation::Window => this.show_initially(),
                    Activation::Application => {}
                }
                if !this.can_activate() {
                    return;
                }
                // SAFETY: The target is registered on this UI thread. Restoring can
                // re-enter window procedures, so recheck it before requesting focus.
                unsafe {
                    if IsIconic(this.hwnd).as_bool() {
                        ShowWindowAsync(this.hwnd, SW_RESTORE).ok().log_err();
                        if !this.can_activate() {
                            return;
                        }
                    }
                    // Windows may deny activation. A launcher forwarding an open
                    // request can grant permission with AllowSetForegroundWindow.
                    let _ = SetForegroundWindow(this.hwnd);
                }
            })
            .detach();
    }

    fn show_initially(&self) {
        if !self.is_registered() {
            return;
        }
        let Some(show) = self.state.pending_show.take() else {
            return;
        };
        if let Some(mut request_frame) = self.state.callbacks.request_frame.take() {
            request_frame(RequestFrameOptions {
                require_presentation: true,
                ..Default::default()
            });
            self.state.callbacks.request_frame.set(Some(request_frame));
        }
        if !self.is_registered() {
            return;
        }
        // SAFETY: The frame callback returned without closing this window.
        unsafe {
            let _ = ShowWindow(self.hwnd, show);
        }
        if self.is_registered() {
            self.state.sync_after_placement();
        }
    }

    fn system_settings(&self) -> &WindowsSystemSettings {
        &self.system_settings
    }
}

#[derive(Default)]
struct Callbacks {
    request_frame: Cell<Option<Box<dyn FnMut(RequestFrameOptions)>>>,
    input: Cell<Option<Box<dyn FnMut(PlatformInput) -> DispatchEventResult>>>,
    active_status_change: Cell<Option<Box<dyn FnMut(bool)>>>,
    visibility_change: Cell<Option<Box<dyn FnMut(WindowVisibility)>>>,
    hovered_status_change: Cell<Option<Box<dyn FnMut(bool)>>>,
    resize: Cell<Option<Box<dyn FnMut(Size<Pixels>, f32)>>>,
    moved: Cell<Option<Box<dyn FnMut()>>>,
    display_changed: Cell<Option<Box<dyn FnMut()>>>,
    should_close: Cell<Option<Box<dyn FnMut() -> bool>>>,
    close: Cell<Option<Box<dyn FnOnce()>>>,
    hit_test_window_control: Cell<Option<Box<dyn FnMut() -> Option<WindowControlArea>>>>,
    appearance_changed: Cell<Option<Box<dyn FnMut()>>>,
}

struct WindowCreateContext {
    inner: Option<Result<Rc<WindowsWindowInner>>>,
    handle: AnyWindowHandle,
    hide_title_bar: bool,
    display: WindowsDisplay,
    is_movable: bool,
    is_resizable: bool,
    is_minimizable: bool,
    min_size: Option<Size<Pixels>>,
    resources: Rc<WindowResources>,
    appearance: WindowAppearance,
    graphics: WindowGraphics,
    modal_owner: Option<HWND>,
    border_offset: WindowBorderOffset,
    restore: Option<Restore>,
}

impl WindowResources {
    pub(crate) fn open(
        self: &Rc<Self>,
        handle: AnyWindowHandle,
        params: WindowParams,
        graphics: WindowGraphics,
    ) -> Result<Box<dyn PlatformWindow>> {
        let this = self.create_window(handle, &params, graphics)?;
        self.registry.register(&this)?;
        this.wake_vsync_if_shown();

        let show = if params.show && !params.focus {
            // Keeps the state the window was created in, while
            // `SW_SHOWNOACTIVATE` would restore a maximized window.
            SW_SHOWNA
        } else if this.state.is_maximized() {
            // For a process's first `SW_SHOW`, Windows uses the launcher's show
            // command instead. Explorer passes `SW_SHOWNORMAL`, which would
            // restore the window.
            SW_SHOWMAXIMIZED
        } else {
            SW_SHOW
        };
        this.state.pending_show.set(Some(show));

        if params.show {
            // Presenting the first frame and `ShowWindow` both need `App` to be
            // free, so show the window once the caller has returned.
            let window = this.clone();
            self.executor
                .spawn(async move { window.show_initially() })
                .detach();
        }

        Ok(Box::new(WindowsWindow { inner: this }))
    }

    fn create_window(
        self: &Rc<Self>,
        handle: AnyWindowHandle,
        params: &WindowParams,
        graphics: WindowGraphics,
    ) -> Result<Rc<WindowsWindowInner>> {
        let windows_build_number = self.windows_build_number;
        #[cfg(test)]
        anyhow::ensure!(
            !params.show || !matches!(graphics, WindowGraphics::Unrendered),
            "unrendered test windows must stay hidden"
        );
        register_window_class(self.icon);
        let owner = match params.kind {
            WindowKind::Normal | WindowKind::PopUp => None,
            WindowKind::AnchoredPopup(_) => return Err(popup::PopupNotSupportedError.into()),
            WindowKind::Floating => {
                // SAFETY: GetActiveWindow only queries the calling UI thread.
                self.registry
                    .get(unsafe { GetActiveWindow() })
                    .filter(|window| window.can_activate() && !window.is_popup())
                    .map(|window| window.hwnd)
            }
            WindowKind::Dialog => {
                // SAFETY: GetActiveWindow only queries the calling UI thread.
                let hwnd = unsafe { GetActiveWindow() };
                (!hwnd.is_invalid()).then_some(hwnd)
            }
        };
        let hide_title_bar = params
            .titlebar
            .as_ref()
            .map(|titlebar| titlebar.appears_transparent)
            .unwrap_or(true);
        let window_name = HSTRING::from(
            params
                .titlebar
                .as_ref()
                .and_then(|titlebar| titlebar.title.as_ref())
                .map(|title| title.as_ref())
                .unwrap_or(""),
        );

        let (mut dwexstyle, dwstyle) = if params.kind == WindowKind::PopUp {
            (WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WINDOW_STYLE(0x0))
        } else {
            let mut dwstyle = WS_SYSMENU;

            if params.is_resizable {
                dwstyle |= WS_THICKFRAME | WS_MAXIMIZEBOX;
            }

            if params.is_minimizable {
                dwstyle |= WS_MINIMIZEBOX;
            }
            let dwexstyle = if params.kind == WindowKind::Dialog {
                dwstyle |= WS_POPUP | WS_CAPTION;
                WS_EX_DLGMODALFRAME
            } else if owner.is_some() {
                dwstyle |= WS_POPUP;
                WINDOW_EX_STYLE::default()
            } else {
                WS_EX_APPWINDOW
            };

            (dwexstyle, dwstyle)
        };
        let dwstyle = dwstyle | WS_CAPTION | WS_CLIPSIBLINGS;
        dwexstyle |= WS_EX_WINDOWEDGE;
        if graphics.uses_direct_composition() {
            dwexstyle |= WS_EX_NOREDIRECTIONBITMAP;
        }

        let hinstance = get_module_handle();
        let target = params
            .display_id
            .and_then(WindowsDisplay::new)
            .or_else(WindowsDisplay::primary_monitor)
            .context("failed to find any monitor")?;
        let appearance = self
            .platform
            .upgrade()
            .context("platform closed")?
            .window_appearance();
        let (display, requested_frame) = restore_bounds(target, params.window_bounds);
        let border_offset =
            WindowBorderOffset::new(dwstyle, dwexstyle, display.dpi(), hide_title_bar)?;
        // The visible border can only be measured once the HWND exists, so start
        // from the usual 1px and correct the placement after creation.
        let window_rect = border_offset.window_rect_for_frame(requested_frame, 1);
        let fullscreen = matches!(params.window_bounds, WindowBounds::Fullscreen(_));
        let frame = RestoreFrame {
            bounds: requested_frame,
            monitor: display.handle,
            capture_scale: display.scale_factor(),
        };
        let (style, rect, restore) = match params.window_bounds {
            WindowBounds::Windowed(_) => (dwstyle, window_rect, None),
            WindowBounds::Maximized(_) => (
                dwstyle | WS_MAXIMIZE,
                window_rect,
                Some(Restore::Maximized(frame)),
            ),
            // `WS_POPUP` keeps Windows from adding `WS_CAPTION`.
            WindowBounds::Fullscreen(_) => (
                (dwstyle & !FRAME_STYLE) | WS_POPUP,
                screen_rect(target.physical_bounds()),
                Some(Restore::Fullscreen {
                    style: dwstyle & WINDOWED_STYLE,
                    frame,
                }),
            ),
        };
        let modal_owner = owner.filter(|_| params.kind == WindowKind::Dialog);
        if let Some(hwnd) = modal_owner {
            // SAFETY: Only a modal dialog disables its owner until WM_DESTROY.
            unsafe {
                let _ = EnableWindow(hwnd, false);
            }
        }
        let mut context = WindowCreateContext {
            inner: None,
            handle,
            hide_title_bar,
            display: if fullscreen { target } else { display },
            is_movable: params.is_movable,
            is_resizable: params.is_resizable,
            is_minimizable: params.is_minimizable,
            min_size: params.window_min_size,
            resources: self.clone(),
            appearance,
            graphics,
            modal_owner,
            border_offset,
            restore,
        };
        let creation_result = unsafe {
            CreateWindowExW(
                dwexstyle,
                WINDOW_CLASS_NAME,
                &window_name,
                style,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                owner,
                None,
                Some(hinstance.into()),
                Some(&context as *const _ as *const _),
            )
        };

        // Failure to create a `WindowsWindowState` can cause window creation to fail,
        // so check the inner result first.
        let this = context.inner.take().transpose()?;
        let hwnd = creation_result?;
        let this = this.unwrap();

        register_drag_drop(&this)?;
        set_non_rude_hwnd(hwnd, !fullscreen);
        configure_dwm_dark_mode(hwnd, appearance, windows_build_number);
        let is_popup = params.kind == WindowKind::PopUp;
        if is_popup {
            hide_dwm_border(hwnd, windows_build_number);
        }
        this.place_requested_frame(
            requested_frame,
            !is_popup && hide_title_bar && windows_build_number >= 22000,
        )
        .log_err();
        if this.state.is_maximized() && target.handle != display.handle {
            this.state.update_restore_frame();
            this.state.place_maximized(target.handle).log_err();
        }
        if let Some(size) = this.state.sync_geometry() {
            this.state.renderer.borrow_mut().resize(size);
        }
        Ok(this)
    }
}

impl rwh::HasWindowHandle for WindowsWindow {
    fn window_handle(&self) -> std::result::Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        let raw = rwh::Win32WindowHandle::new(unsafe {
            NonZeroIsize::new_unchecked(self.inner.hwnd.0 as isize)
        })
        .into();
        Ok(unsafe { rwh::WindowHandle::borrow_raw(raw) })
    }
}

impl rwh::HasDisplayHandle for WindowsWindow {
    fn display_handle(&self) -> std::result::Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::windows())
    }
}

impl Drop for WindowsWindow {
    fn drop(&mut self) {
        if self.inner.destroyed.get() {
            return;
        }
        self.inner.unregister();
        // Hiding the HWND can report deactivation and visibility changes after
        // the GPUI window is gone.
        self.inner.state.callbacks.active_status_change.take();
        self.inner.state.callbacks.visibility_change.take();
        self.inner.state.callbacks.request_frame.take();
        self.inner.dialog_owner.close();
        unsafe { ShowWindowAsync(self.inner.hwnd, SW_HIDE).ok().log_err() };
        let this = self.inner.clone();
        let destruction = self.inner.resources.executor.spawn(async move {
            this.dialog_owner.when_idle().await;
            if this.destroyed.get() {
                return;
            }
            // SAFETY: the owner thread still has a live HWND and no dialog is using it.
            unsafe {
                DestroyWindow(this.hwnd).log_err();
            }
        });
        if let Some(platform) = self.inner.resources.platform.upgrade() {
            platform.track_window_destruction(destruction);
        } else {
            destruction.detach();
        }
    }
}

impl PlatformWindow for WindowsWindow {
    fn debug_state(&self) -> serde_json::Value {
        let state = &self.state;
        let restore = state.restore.get().map(|restore| {
            let (mode, frame) = match restore {
                Restore::Maximized(frame) => ("maximized", frame),
                Restore::Fullscreen { frame, style: _ } => ("fullscreen", frame),
            };
            serde_json::json!({
                "mode": mode,
                "frame": frame.bounds,
                "capture_scale": frame.capture_scale,
            })
        });
        let display = state.display.get();
        let cached = serde_json::json!({
            "frame": state.frame.get(),
            "client_size": state.client_size.get(),
            "scale_factor": state.scale_factor.get(),
            "monitor_bounds": display.physical_bounds(),
            "restore": restore,
            "last_visibility": state.last_visibility.get().map(|value| format!("{value:?}")),
            "frame_requested": state.frame_requested.load(Ordering::Relaxed),
            "force_render_pending": state.force_render_pending.get(),
        });
        let hwnd = self.hwnd;
        let native = (!self.destroyed.get()).then(|| {
            let placement = state.placement().ok().map(|placement| {
                serde_json::json!({
                    "show_cmd": placement.showCmd,
                    "flags": placement.flags.0,
                    "normal_position": rect_bounds(placement.rcNormalPosition),
                })
            });
            let mut client = RECT::default();
            // SAFETY: These queries run on the HWND's owner thread. The client
            // rectangle is writable and no handles escape the snapshot.
            let (dpi, monitor, client_size) = unsafe {
                let dpi = NonZeroU32::new(GetDpiForWindow(hwnd));
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
                let client_size = GetClientRect(hwnd, &mut client)
                    .ok()
                    .map(|()| rect_bounds(client).size);
                (dpi, monitor, client_size)
            };
            let monitor = (!monitor.is_invalid()).then_some(monitor);
            // SAFETY: These queries only compare or inspect the live window handle.
            let (active, visible, minimized, maximized) = unsafe {
                (
                    GetActiveWindow() == hwnd,
                    IsWindowVisible(hwnd).as_bool(),
                    IsIconic(hwnd).as_bool(),
                    IsZoomed(hwnd).as_bool(),
                )
            };
            serde_json::json!({
                "frame": state.measure_frame().ok(),
                "client_size": client_size,
                "dpi": dpi,
                "scale_factor": dpi.map(|dpi| dpi.get() as f32 / USER_DEFAULT_SCREEN_DPI as f32),
                "monitor_matches_cache": monitor.map(|monitor| monitor == display.handle),
                "monitor_bounds": monitor.and_then(|monitor| get_monitor_info(monitor).ok())
                    .map(|info| rect_bounds(info.monitorInfo.rcMonitor)),
                "active": active,
                "visible": visible,
                "minimized": minimized,
                "maximized": maximized,
                "cloaked": window_cloaked(hwnd),
                "placement": placement,
            })
        });
        serde_json::json!({
            "destroyed": self.destroyed.get(),
            "geometry_units": "device_pixels",
            "cached": cached,
            "native": native,
        })
    }

    fn bounds(&self) -> Bounds<Pixels> {
        self.state.bounds()
    }

    fn is_maximized(&self) -> bool {
        self.state.is_maximized()
    }

    fn window_bounds(&self) -> WindowBounds {
        self.state.window_bounds()
    }

    /// get the logical size of the app's drawable area.
    ///
    /// Currently, GPUI uses the logical size of the app to handle mouse interactions (such as
    /// whether the mouse collides with other elements of GPUI).
    fn content_size(&self) -> Size<Pixels> {
        self.state.content_size()
    }

    fn resize(&mut self, size: Size<Pixels>) {
        let this = self.inner.clone();
        let size = size.to_device_pixels(self.scale_factor());
        let (left, top, right, bottom) = self.state.border_offset.sides();

        self.inner
            .resources
            .executor
            .spawn(async move {
                if this.destroyed.get() {
                    return;
                }
                // SAFETY: The window is still alive and this task runs on its UI thread.
                unsafe {
                    SetWindowPos(
                        this.hwnd,
                        None,
                        0,
                        0,
                        size.width.0 + left + right,
                        size.height.0 + top + bottom,
                        SWP_NOMOVE,
                    )
                    .context("unable to set window content size")
                    .log_err();
                }
                this.state.sync_after_placement();
            })
            .detach();
    }

    fn set_bounds(&mut self, bounds: Bounds<Pixels>, display_id: Option<DisplayId>) {
        let this = self.inner.clone();
        self.inner
            .resources
            .executor
            .spawn(async move {
                if this.destroyed.get() || this.state.is_fullscreen() || this.state.is_maximized() {
                    return;
                }
                // SAFETY: `this.hwnd` is still live (checked above) and this task runs on the UI thread.
                if unsafe { IsIconic(this.hwnd) }.as_bool() {
                    return;
                }
                let scale_factor = match display_id {
                    Some(display_id) => {
                        let Some(display) = WindowsDisplay::new(display_id) else {
                            return;
                        };
                        display.scale_factor()
                    }
                    None => this.state.scale_factor.get(),
                };
                let frame = bounds.to_device_pixels(scale_factor);
                this.state
                    .place_frame(frame, SET_WINDOW_POS_FLAGS::default());
                this.reconcile_display(this.hwnd);
                this.state.sync_after_placement();
            })
            .detach();
    }

    fn scale_factor(&self) -> f32 {
        self.state.scale_factor.get()
    }

    fn appearance(&self) -> WindowAppearance {
        self.state.appearance.get()
    }

    fn display(&self) -> Option<Rc<dyn PlatformDisplay>> {
        Some(Rc::new(self.state.display.get()))
    }

    fn mouse_position(&self) -> Point<Pixels> {
        let scale_factor = self.scale_factor();
        let point = unsafe {
            let mut point: POINT = std::mem::zeroed();
            GetCursorPos(&mut point)
                .context("unable to get cursor position")
                .log_err();
            ScreenToClient(self.inner.hwnd, &mut point).ok().log_err();
            point
        };
        logical_point(point.x as f32, point.y as f32, scale_factor)
    }

    fn modifiers(&self) -> Modifiers {
        current_modifiers()
    }

    fn capslock(&self) -> Capslock {
        current_capslock()
    }

    fn set_input_handler(&mut self, input_handler: PlatformInputHandler) {
        self.state.input_handler.set(Some(input_handler));
    }

    fn take_input_handler(&mut self) -> Option<PlatformInputHandler> {
        self.state.input_handler.take()
    }

    fn prompt(
        &self,
        level: PromptLevel,
        msg: &str,
        detail: Option<&str>,
        answers: &[PromptButton],
    ) -> Option<Receiver<usize>> {
        Some(self.inner.dialog_owner.prompt(
            &self.inner.resources.executor,
            level,
            msg,
            detail,
            answers,
        ))
    }

    fn activate(&self) {
        self.inner.activate(Activation::Window);
    }

    fn request_attention(&self) {
        if self.is_active() {
            return;
        }

        let hwnd = self.inner.hwnd;
        self.inner
            .resources
            .executor
            .spawn(async move {
                let info = FLASHWINFO {
                    cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                    hwnd,
                    dwFlags: FLASHW_ALL,
                    uCount: 1,
                    dwTimeout: 0,
                };
                unsafe { FlashWindowEx(&info).ok().log_err() };
            })
            .detach();
    }

    fn is_active(&self) -> bool {
        self.inner.hwnd == unsafe { GetActiveWindow() }
    }

    fn visibility(&self) -> WindowVisibility {
        self.inner.visibility()
    }

    fn is_hovered(&self) -> bool {
        self.inner.is_hovered()
    }

    fn background_appearance(&self) -> WindowBackgroundAppearance {
        self.state.background_appearance.get()
    }

    fn is_subpixel_rendering_supported(&self) -> bool {
        true
    }

    fn get_title(&self) -> String {
        // SAFETY: This window owns a live HWND on the calling thread.
        let length = unsafe { GetWindowTextLengthW(self.inner.hwnd) };
        if length == 0 {
            return String::new();
        }
        let mut title = vec![0; length as usize + 1];
        // SAFETY: The slice includes space for the terminator. Windows writes
        // at most the slice length and does not retain the buffer.
        let written = unsafe { GetWindowTextW(self.inner.hwnd, &mut title) };
        String::from_utf16_lossy(&title[..written as usize])
    }

    fn set_title(&mut self, title: &str) {
        unsafe { SetWindowTextW(self.inner.hwnd, &HSTRING::from(title)) }
            .inspect_err(|e| log::error!("Set title failed: {e}"))
            .ok();
    }

    fn set_background_appearance(&self, next: WindowBackgroundAppearance) {
        apply_background_appearance(
            self.inner.hwnd,
            self.inner.resources.windows_build_number,
            &self.state.background_appearance,
            next,
        )
        .log_err();
    }

    fn minimize(&self) {
        if self.state.pending_show.get().is_some() {
            self.state.pending_show.set(Some(SW_SHOWMINNOACTIVE));
            return;
        }
        let hwnd = self.inner.hwnd;
        self.inner
            .resources
            .executor
            .spawn(async move {
                unsafe { ShowWindowAsync(hwnd, SW_MINIMIZE).ok().log_err() };
            })
            .detach();
    }

    fn zoom(&self) {
        // SAFETY: The window is live and belongs to this UI thread.
        if unsafe { IsWindowVisible(self.inner.hwnd) }.as_bool() {
            self.inner.toggle_maximize();
        } else if self.state.pending_show.get().is_some() {
            // Windows can't maximize a hidden window without showing it,
            // so maximize it when it is first shown.
            self.state.pending_show.set(Some(SW_SHOWMAXIMIZED));
        }
    }

    fn toggle_fullscreen(&self) {
        self.inner.toggle_fullscreen();
    }

    fn is_fullscreen(&self) -> bool {
        self.state.is_fullscreen()
    }

    fn on_request_frame(&self, callback: Box<dyn FnMut(RequestFrameOptions)>) {
        self.state.callbacks.request_frame.set(Some(callback));
    }

    fn on_input(&self, callback: Box<dyn FnMut(PlatformInput) -> DispatchEventResult>) {
        self.state.callbacks.input.set(Some(callback));
    }

    fn on_active_status_change(&self, callback: Box<dyn FnMut(bool)>) {
        self.inner
            .state
            .callbacks
            .active_status_change
            .set(Some(callback));
    }

    fn on_visibility_change(&self, callback: Box<dyn FnMut(WindowVisibility)>) {
        self.inner
            .state
            .last_visibility
            .set(Some(self.inner.visibility()));
        self.inner
            .state
            .callbacks
            .visibility_change
            .set(Some(callback));
    }

    fn on_hover_status_change(&self, callback: Box<dyn FnMut(bool)>) {
        self.inner
            .state
            .callbacks
            .hovered_status_change
            .set(Some(callback));
    }

    fn on_resize(&self, callback: Box<dyn FnMut(Size<Pixels>, f32)>) {
        self.state.callbacks.resize.set(Some(callback));
    }

    fn on_display_changed(&self, callback: Box<dyn FnMut()>) {
        self.state.callbacks.display_changed.set(Some(callback));
    }

    fn on_moved(&self, callback: Box<dyn FnMut()>) {
        self.state.callbacks.moved.set(Some(callback));
    }

    fn on_should_close(&self, callback: Box<dyn FnMut() -> bool>) {
        self.state.callbacks.should_close.set(Some(callback));
    }

    fn on_close(&self, callback: Box<dyn FnOnce()>) {
        self.state.callbacks.close.set(Some(callback));
    }

    fn on_hit_test_window_control(&self, callback: Box<dyn FnMut() -> Option<WindowControlArea>>) {
        self.inner
            .state
            .callbacks
            .hit_test_window_control
            .set(Some(callback));
    }

    fn on_appearance_changed(&self, callback: Box<dyn FnMut()>) {
        self.inner
            .state
            .callbacks
            .appearance_changed
            .set(Some(callback));
    }

    fn draw(&self, scene: &Scene) -> gpui::DrawOutcome {
        self.state
            .renderer
            .borrow_mut()
            .draw(scene, self.state.background_appearance.get())
            .log_err();
        // As with the display link on macOS, the window goes idle only after a
        // frame that neither presents nor asks for another. This keeps the
        // presentation GPUI sustains after high-rate input going.
        self.request_vsync_frame();
        gpui::DrawOutcome::Presented
    }

    fn schedule_frame(&self) {
        self.request_vsync_frame();
    }

    fn frame_waker(&self) -> Option<Rc<dyn Fn()>> {
        let window = Rc::downgrade(&self.inner);
        Some(Rc::new(move || {
            if let Some(window) = window.upgrade() {
                window.request_vsync_frame();
            }
        }))
    }

    #[cfg(feature = "test-support")]
    fn render_to_image(&self, scene: &Scene) -> anyhow::Result<gpui::BgraImage> {
        self.state
            .renderer
            .borrow_mut()
            .render_to_image(scene, self.state.background_appearance.get())
    }

    fn sprite_atlas(&self) -> Rc<dyn PlatformAtlas> {
        self.state.renderer.borrow().sprite_atlas()
    }

    fn get_raw_handle(&self) -> HWND {
        self.inner.hwnd
    }

    fn gpu_specs(&self) -> Option<GpuSpecs> {
        self.state.renderer.borrow().gpu_specs()
    }

    fn update_ime_position(&self, bounds: Bounds<Pixels>) {
        let scale_factor = self.state.scale_factor.get();
        let caret_position = POINT {
            x: (bounds.origin.x.as_f32() * scale_factor) as i32,
            y: (bounds.origin.y.as_f32() * scale_factor) as i32
                + ((bounds.size.height.as_f32() * scale_factor) as i32 / 2),
        };

        self.inner
            .update_ime_position(self.inner.hwnd, caret_position);
    }

    fn show_window_menu(&self, position: Point<Pixels>) {
        let position = position.scale(self.scale_factor());
        let mut screen = POINT {
            x: position.x.as_f32().round() as i32,
            y: position.y.as_f32().round() as i32,
        };
        // SAFETY: The window is alive and screen is a writable client point.
        if unsafe { ClientToScreen(self.hwnd, &mut screen) }.as_bool() {
            let packed = (screen.y as u32) << 16 | screen.x as u16 as u32;
            self.request_window_menu(LPARAM(packed as isize));
        }
    }

    fn start_window_move(&self) {
        if self.is_movable {
            self.request_window_drag(HTCAPTION);
        }
    }

    fn start_window_resize(&self, edge: ResizeEdge) {
        if !self.is_resizable || self.state.is_maximized() {
            return;
        }
        self.request_window_drag(match edge {
            ResizeEdge::Top => HTTOP,
            ResizeEdge::TopRight => HTTOPRIGHT,
            ResizeEdge::Right => HTRIGHT,
            ResizeEdge::BottomRight => HTBOTTOMRIGHT,
            ResizeEdge::Bottom => HTBOTTOM,
            ResizeEdge::BottomLeft => HTBOTTOMLEFT,
            ResizeEdge::Left => HTLEFT,
            ResizeEdge::TopLeft => HTTOPLEFT,
        });
    }

    fn can_start_external_drag(&self) -> bool {
        true
    }

    fn start_external_drag(&self, payload: &ExternalDragPayload) -> bool {
        let ExternalDragPayload::Files(paths) = payload;
        // Encode the paths now so a payload with nothing draggable declines the drag
        // instead of handing GPUI's drag to an OS drag that never starts.
        let global = match drop_files_global(paths) {
            Ok(global) => global,
            Err(error) => {
                log::warn!("start_external_drag declined: {error:#}");
                return false;
            }
        };
        self.state.pending_external_drag.replace(Some(global));
        // SAFETY: `self.hwnd` is this window's handle, and the message carries no pointers.
        let posted = unsafe {
            PostMessageW(
                Some(self.hwnd),
                WM_GPUI_START_EXTERNAL_DRAG,
                WPARAM(self.resources.validation_number),
                LPARAM(0),
            )
        }
        .log_err()
        .is_some();
        if !posted {
            self.state.pending_external_drag.take();
        }
        posted
    }

    fn play_system_bell(&self) {
        // MB_OK: The sound specified as the Windows Default Beep sound.
        let _ = unsafe { MessageBeep(MB_OK) };
    }

    fn a11y_init(&self, callbacks: gpui::A11yCallbacks) {
        let action_handler = A11yActionHandler(callbacks.action);
        let is_focused = unsafe { GetForegroundWindow() } == self.inner.hwnd;

        let adapter = accesskit_windows::Adapter::new(
            accesskit_windows::HWND(self.inner.hwnd.0),
            is_focused,
            action_handler,
        );

        let activation_handler = A11yActivationHandler {
            callback: callbacks.activation,
        };

        *self.state.a11y.adapter.borrow_mut() = Some(A11yAdapter {
            adapter,
            activation_handler,
        });
    }

    fn a11y_tree_update(&self, tree_update: accesskit::TreeUpdate) {
        let events = self
            .state
            .a11y
            .with_adapter(|a11y| a11y.adapter.update_if_active(|| tree_update));
        // Release the adapter before raising events, because
        // `events.raise()` calls `UiaRaiseAutomationPropertyChangedEvent`
        // which may send a nested `WM_GETOBJECT` back into this window
        // procedure, re-entering `handle_wm_getobject` which also needs the adapter.
        if let Some(events) = events {
            events.raise();
        }
    }

    fn a11y_update_window_bounds(&self) {
        // Windows UIA handles window bounds tracking automatically.
    }
}

#[derive(Default)]
struct A11yState {
    adapter: RefCell<Option<A11yAdapter>>,
    pending_focus: Cell<Option<bool>>,
}

impl A11yState {
    fn with_adapter<T>(&self, f: impl FnOnce(&mut A11yAdapter) -> Option<T>) -> Option<T> {
        let result = self.adapter.borrow_mut().as_mut().and_then(f);
        self.flush_pending_focus();
        result
    }

    fn flush_pending_focus(&self) {
        if let Some(focused) = self.pending_focus.take() {
            self.update_window_focus(focused);
        }
    }

    fn update_window_focus(&self, focused: bool) {
        // A nested message loop can run the activation task while AccessKit is still
        // building the tree. The outer borrow will apply the latest focus on return.
        let Ok(mut adapter) = self.adapter.try_borrow_mut() else {
            self.pending_focus.set(Some(focused));
            return;
        };
        let events = adapter
            .as_mut()
            .and_then(|a11y| a11y.adapter.update_window_focus_state(focused));
        drop(adapter);
        if let Some(events) = events {
            events.raise();
        }
    }
}

struct A11yAdapter {
    adapter: accesskit_windows::Adapter,
    activation_handler: A11yActivationHandler,
}

struct A11yActivationHandler {
    callback: Box<dyn Fn() -> Option<accesskit::TreeUpdate> + Send + 'static>,
}

impl accesskit::ActivationHandler for A11yActivationHandler {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        (self.callback)()
    }
}

struct A11yActionHandler(Box<dyn Fn(accesskit::ActionRequest) + Send + 'static>);

impl accesskit::ActionHandler for A11yActionHandler {
    fn do_action(&mut self, request: accesskit::ActionRequest) {
        (self.0)(request);
    }
}

#[implement(IDropTarget)]
struct WindowsDragDropHandler(Rc<WindowsWindowInner>);

impl WindowsDragDropHandler {
    fn handle_drag_drop(&self, input: PlatformInput) {
        if let Some(mut func) = self.0.state.callbacks.input.take() {
            func(input);
            self.0.state.callbacks.input.set(Some(func));
        }
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for WindowsDragDropHandler_Impl {
    fn DragEnter(
        &self,
        pdataobj: windows::core::Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe {
            let idata_obj = pdataobj.ok()?;
            let config = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut() as _,
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as _,
            };
            let cursor_position = POINT { x: pt.x, y: pt.y };
            if idata_obj.QueryGetData(&config as _) == S_OK {
                *pdweffect = DROPEFFECT_COPY;
                let Some(mut idata) = idata_obj.GetData(&config as _).log_err() else {
                    return Ok(());
                };
                if idata.u.hGlobal.is_invalid() {
                    return Ok(());
                }
                let hdrop = HDROP(idata.u.hGlobal.0);
                let mut paths = SmallVec::<[PathBuf; 2]>::new();
                with_file_names(hdrop, |file_name| {
                    if let Some(path) = PathBuf::from_str(&file_name).log_err() {
                        paths.push(path);
                    }
                });
                ReleaseStgMedium(&mut idata);
                let mut cursor_position = cursor_position;
                ScreenToClient(self.0.hwnd, &mut cursor_position)
                    .ok()
                    .log_err();
                let scale_factor = self.0.state.scale_factor.get();
                let input = PlatformInput::FileDrop(FileDropEvent::Entered {
                    position: logical_point(
                        cursor_position.x as f32,
                        cursor_position.y as f32,
                        scale_factor,
                    ),
                    paths: ExternalPaths(paths),
                });
                self.handle_drag_drop(input);
            } else {
                *pdweffect = DROPEFFECT_NONE;
            }
            self.0
                .resources
                .drop_target_helper
                .DragEnter(self.0.hwnd, idata_obj, &cursor_position, *pdweffect)
                .log_err();
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let mut cursor_position = POINT { x: pt.x, y: pt.y };
        unsafe {
            *pdweffect = DROPEFFECT_COPY;
            self.0
                .resources
                .drop_target_helper
                .DragOver(&cursor_position, *pdweffect)
                .log_err();
            ScreenToClient(self.0.hwnd, &mut cursor_position)
                .ok()
                .log_err();
        }
        let scale_factor = self.0.state.scale_factor.get();
        let input = PlatformInput::FileDrop(FileDropEvent::Pending {
            position: logical_point(
                cursor_position.x as f32,
                cursor_position.y as f32,
                scale_factor,
            ),
        });
        self.handle_drag_drop(input);

        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        unsafe {
            self.0.resources.drop_target_helper.DragLeave().log_err();
        }
        let input = PlatformInput::FileDrop(FileDropEvent::Exited);
        self.handle_drag_drop(input);

        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: windows::core::Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let idata_obj = pdataobj.ok()?;
        let mut cursor_position = POINT { x: pt.x, y: pt.y };
        unsafe {
            *pdweffect = DROPEFFECT_COPY;
            self.0
                .resources
                .drop_target_helper
                .Drop(idata_obj, &cursor_position, *pdweffect)
                .log_err();
            ScreenToClient(self.0.hwnd, &mut cursor_position)
                .ok()
                .log_err();
        }
        let scale_factor = self.0.state.scale_factor.get();
        let input = PlatformInput::FileDrop(FileDropEvent::Submit {
            position: logical_point(
                cursor_position.x as f32,
                cursor_position.y as f32,
                scale_factor,
            ),
        });
        self.handle_drag_drop(input);

        Ok(())
    }
}

/// Runs the OS drag loop for `global`, the `CF_HDROP` data built by [`drop_files_global`].
fn start_file_drag(hwnd: HWND, global: Owned<HGLOBAL>) -> Result<DROPEFFECT> {
    // SAFETY: `hwnd` is the source window's handle. `format` and `medium` describe `global`,
    // a valid moveable global holding `CF_HDROP` data, and both outlive the `SetData` call.
    // With `fRelease` set, a successful `SetData` takes ownership of `global`, so it is
    // forgotten rather than freed; on failure `?` returns and `global` frees it. The data
    // object keeps the data alive for as long as drop targets can query it.
    unsafe {
        let data_object: IDataObject = SHCreateDataObject(None, None, None::<&IDataObject>)?;
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as _,
        };
        let medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as _,
            u: STGMEDIUM_0 { hGlobal: *global },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        };
        data_object.SetData(&format, &medium, true)?;
        // `SetData` took ownership of the handle and frees it when the data object is released.
        // Dropping `global` would free it while drop targets can still read it.
        std::mem::forget(global);
        Ok(SHDoDragDrop(
            Some(hwnd),
            &data_object,
            None::<&IDropSource>,
            DROPEFFECT_COPY,
        )?)
    }
}

fn drop_files_global(paths: &FileDragPaths) -> Result<Owned<HGLOBAL>> {
    let mut files = DropFiles::default();
    for (path, _) in paths.entries() {
        if let Err(error) = files.push(path) {
            log::warn!("start_external_drag skipped path: {error}");
        }
    }
    files.into_global()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CaptionButton {
    Minimize,
    Maximize,
    Close,
}

impl CaptionButton {
    fn from_hit(hit: u32) -> Option<Self> {
        match hit {
            HTMINBUTTON => Some(Self::Minimize),
            HTMAXBUTTON => Some(Self::Maximize),
            HTCLOSE => Some(Self::Close),
            _ => None,
        }
    }
}

/// Tracks capture separately from permission to perform the caption action.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum CaptionButtonPress {
    #[default]
    Idle,
    /// The app consumed the down but still needs a matching release.
    AppHandled,
    Held(CaptionButton),
}

impl CaptionButtonPress {
    fn is_held(self) -> bool {
        self != Self::Idle
    }
}

#[derive(Debug, Clone)]
struct ClickState {
    button: Cell<MouseButton>,
    last_click: Cell<Instant>,
    last_position: Cell<Point<DevicePixels>>,
    double_click_spatial_tolerance_width: Cell<i32>,
    double_click_spatial_tolerance_height: Cell<i32>,
    double_click_interval: Cell<Duration>,
    current_count: Cell<usize>,
}

impl ClickState {
    fn new() -> Self {
        let double_click_spatial_tolerance_width = unsafe { GetSystemMetrics(SM_CXDOUBLECLK) };
        let double_click_spatial_tolerance_height = unsafe { GetSystemMetrics(SM_CYDOUBLECLK) };
        let double_click_interval = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);

        ClickState {
            button: Cell::new(MouseButton::Left),
            last_click: Cell::new(Instant::now()),
            last_position: Cell::new(Point::default()),
            double_click_spatial_tolerance_width: Cell::new(double_click_spatial_tolerance_width),
            double_click_spatial_tolerance_height: Cell::new(double_click_spatial_tolerance_height),
            double_click_interval: Cell::new(double_click_interval),
            current_count: Cell::new(0),
        }
    }

    /// update self and return the needed click count
    fn update(&self, button: MouseButton, new_position: Point<DevicePixels>) -> usize {
        if self.button.get() == button && self.is_double_click(new_position) {
            self.current_count.update(|it| it + 1);
        } else {
            self.current_count.set(1);
        }
        self.last_click.set(Instant::now());
        self.last_position.set(new_position);
        self.button.set(button);

        self.current_count.get()
    }

    fn system_update(&self, wparam: usize) {
        match wparam {
            // SPI_SETDOUBLECLKWIDTH
            29 => self
                .double_click_spatial_tolerance_width
                .set(unsafe { GetSystemMetrics(SM_CXDOUBLECLK) }),
            // SPI_SETDOUBLECLKHEIGHT
            30 => self
                .double_click_spatial_tolerance_height
                .set(unsafe { GetSystemMetrics(SM_CYDOUBLECLK) }),
            // SPI_SETDOUBLECLICKTIME
            32 => self
                .double_click_interval
                .set(Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)),
            _ => {}
        }
    }

    #[inline]
    fn is_double_click(&self, new_position: Point<DevicePixels>) -> bool {
        let diff = self.last_position.get() - new_position;

        self.last_click.get().elapsed() < self.double_click_interval.get()
            && diff.x.0.abs() <= self.double_click_spatial_tolerance_width.get()
            && diff.y.0.abs() <= self.double_click_spatial_tolerance_height.get()
    }
}

/// Removed from a window's style to make it fullscreen.
const FRAME_STYLE: WINDOW_STYLE = WINDOW_STYLE(
    WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0,
);

/// Saved when a window becomes fullscreen and put back when it leaves.
const WINDOWED_STYLE: WINDOW_STYLE = WINDOW_STYLE(FRAME_STYLE.0 | WS_POPUP.0);

#[derive(Copy, Clone)]
enum Restore {
    Maximized(RestoreFrame),
    Fullscreen {
        style: WINDOW_STYLE,
        frame: RestoreFrame,
    },
}

#[derive(Copy, Clone)]
struct RestoreFrame {
    bounds: Bounds<DevicePixels>,
    monitor: HMONITOR,
    capture_scale: f32,
}

impl RestoreFrame {
    fn scale_factor(self) -> f32 {
        match get_scale_factor_for_monitor(self.monitor) {
            Ok(scale) => scale,
            Err(error) if error.code() == E_HANDLE => self.capture_scale,
            Err(error) => {
                gpui_util::log_err(&error);
                self.capture_scale
            }
        }
    }

    fn logical(self) -> Bounds<Pixels> {
        self.bounds.to_pixels(self.scale_factor())
    }
}

#[repr(C)]
struct WINDOWCOMPOSITIONATTRIBDATA {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

type Color = (u8, u8, u8, u8);

/// WINDOWPLACEMENT uses workspace coordinates for top-level windows except tool windows.
#[derive(Clone, Copy, Default)]
struct WorkspaceOffset {
    x: i32,
    y: i32,
}

impl WorkspaceOffset {
    fn resolve(
        rect: RECT,
        style: WINDOW_EX_STYLE,
        current: HMONITOR,
        monitors: impl Iterator<Item = (HMONITOR, MONITORINFO)>,
        monitor_for_rect: impl Fn(&RECT) -> HMONITOR,
    ) -> Option<(HMONITOR, RECT)> {
        // At a work-area boundary both translations can be valid.
        monitors
            .filter_map(|(monitor, info)| {
                let screen = Self::new(style, &info).to_screen(rect);
                (monitor_for_rect(&screen) == monitor).then_some((monitor, screen))
            })
            .max_by_key(|(monitor, _)| *monitor == current)
    }

    fn new(style: WINDOW_EX_STYLE, info: &MONITORINFO) -> Self {
        if style.contains(WS_EX_TOOLWINDOW) {
            return Self::default();
        }
        Self {
            x: info.rcWork.left - info.rcMonitor.left,
            y: info.rcWork.top - info.rcMonitor.top,
        }
    }

    fn to_screen(self, rect: RECT) -> RECT {
        RECT {
            left: rect.left + self.x,
            top: rect.top + self.y,
            right: rect.right + self.x,
            bottom: rect.bottom + self.y,
        }
    }

    fn to_workspace(self, rect: RECT) -> RECT {
        RECT {
            left: rect.left - self.x,
            top: rect.top - self.y,
            right: rect.right - self.x,
            bottom: rect.bottom - self.y,
        }
    }
}

#[derive(Debug, Default, Clone)]
struct WindowBorderOffset {
    width_offset: Cell<i32>,
    height_offset: Cell<i32>,
    /// Distance from the window rect's top-left corner to the client area's, in device pixels.
    /// Without a system title bar only the visible DWM border remains above the client.
    left_offset: Cell<i32>,
    top_offset: Cell<i32>,
    caption_height: Cell<i32>,
}

impl WindowBorderOffset {
    fn set_top(&self, top: i32) {
        let delta = top - self.top_offset.replace(top);
        self.height_offset.set(self.height_offset.get() + delta);
    }

    fn new(
        style: WINDOW_STYLE,
        ex_style: WINDOW_EX_STYLE,
        dpi: u32,
        hide_title_bar: bool,
    ) -> anyhow::Result<Self> {
        let mut frame = RECT::default();
        unsafe { AdjustWindowRectExForDpi(&mut frame, style, false, ex_style, dpi)? };
        let top = if hide_title_bar { 0 } else { -frame.top };
        let this = Self::default();
        this.left_offset.set(-frame.left);
        this.top_offset.set(top);
        this.width_offset.set(frame.right - frame.left);
        this.height_offset.set(top + frame.bottom);
        this.caption_height.set(-frame.top);
        Ok(this)
    }

    /// Recomputes the frame from the window's current styles at `dpi`.
    fn update(&self, hwnd: HWND, dpi: u32, hide_title_bar: bool) -> anyhow::Result<()> {
        let style = WINDOW_STYLE(get_window_long(hwnd, GWL_STYLE) as _);
        let ex_style = WINDOW_EX_STYLE(get_window_long(hwnd, GWL_EXSTYLE) as _);
        let new = Self::new(style, ex_style, dpi, hide_title_bar)?;
        if hide_title_bar
            && !ex_style.contains(WS_EX_TOOLWINDOW)
            && let Ok(thickness) = visible_frame_thickness(hwnd)
        {
            new.set_top(thickness);
        }
        self.left_offset.set(new.left_offset.get());
        self.top_offset.set(new.top_offset.get());
        self.width_offset.set(new.width_offset.get());
        self.height_offset.set(new.height_offset.get());
        self.caption_height.set(new.caption_height.get());
        Ok(())
    }

    fn invisible_borders(&self, thickness: i32) -> Edges<DevicePixels> {
        let (left, _, right, bottom) = self.sides();
        Edges {
            top: DevicePixels(0),
            right: DevicePixels(right - thickness),
            bottom: DevicePixels(bottom - thickness),
            left: DevicePixels(left - thickness),
        }
    }

    fn window_rect_for_frame(&self, frame: Bounds<DevicePixels>, thickness: i32) -> RECT {
        screen_rect(frame.extend(self.invisible_borders(thickness)))
    }

    fn frame_for_window_rect(&self, rect: RECT, thickness: i32) -> Bounds<DevicePixels> {
        rect_bounds(rect).extend(
            self.invisible_borders(thickness)
                .map(|side| DevicePixels(-side.0)),
        )
    }

    fn caption_height(&self) -> i32 {
        self.caption_height.get()
    }

    /// Frame thickness on the left, top, right and bottom, in device pixels.
    fn sides(&self) -> (i32, i32, i32, i32) {
        let (width, height) = (self.width_offset.get(), self.height_offset.get());
        let left = self.left_offset.get().clamp(0, width.max(0));
        let top = self.top_offset.get().clamp(0, height.max(0));
        (left, top, width - left, height - top)
    }
}

const WINDOW_CLASS_NAME: PCWSTR = w!("GPUI::Window");

fn register_window_class(icon_handle: HICON) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_procedure),
            hIcon: icon_handle,
            lpszClassName: PCWSTR(WINDOW_CLASS_NAME.as_ptr()),
            style: CS_HREDRAW | CS_VREDRAW,
            hInstance: get_module_handle().into(),
            hbrBackground: unsafe { CreateSolidBrush(COLORREF(0x00000000)) },
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc) };
    });
}

unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let window_params = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        let window_creation_context = window_params.lpCreateParams as *mut WindowCreateContext;
        let window_creation_context = unsafe { &mut *window_creation_context };
        return match WindowsWindowInner::new(window_creation_context, hwnd) {
            Ok(window_state) => {
                let weak = Box::new(Rc::downgrade(&window_state));
                unsafe { set_window_long(hwnd, GWLP_USERDATA, Box::into_raw(weak) as isize) };
                window_creation_context.inner = Some(Ok(window_state));
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            Err(error) => {
                window_creation_context.inner = Some(Err(error));
                LRESULT(0)
            }
        };
    }

    let ptr = get_window_long(hwnd, GWLP_USERDATA) as *mut Weak<WindowsWindowInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let inner = unsafe { &*ptr };
    let result = if let Some(inner) = inner.upgrade() {
        if msg == WM_NCDESTROY {
            inner.dialog_owner.close();
        }
        let result = match inner.handle_msg(hwnd, msg, wparam, lparam) {
            Some(result) => LRESULT(result),
            // SAFETY: Forward the original, unhandled message while the window is live.
            None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        };
        // WM_SHOWWINDOW can precede the visibility change. Let DefWindowProc
        // deliver nested size messages and restore the frame callback first.
        if matches!(msg, WM_WINDOWPOSCHANGED | WM_STYLECHANGED | WM_SIZE) {
            inner.wake_vsync_if_shown();
        }
        result
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    };

    if msg == WM_NCDESTROY {
        unsafe { set_window_long(hwnd, GWLP_USERDATA, 0) };
        unsafe { drop(Box::from_raw(ptr)) };
    }

    result
}

fn get_module_handle() -> HMODULE {
    unsafe {
        let mut h_module = std::mem::zeroed();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            WINDOW_CLASS_NAME,
            &mut h_module,
        )
        .expect("Unable to get module handle"); // this should never fail

        h_module
    }
}

fn register_drag_drop(window: &Rc<WindowsWindowInner>) -> Result<()> {
    let window_handle = window.hwnd;
    let handler = WindowsDragDropHandler(window.clone());
    // The lifetime of `IDropTarget` is handled by Windows, it won't release until
    // we call `RevokeDragDrop`.
    // So, it's safe to drop it here.
    let drag_drop_handler: IDropTarget = handler.into();
    unsafe {
        RegisterDragDrop(window_handle, &drag_drop_handler)
            .context("unable to register drag-drop event")?;
    }
    Ok(())
}

fn screen_rect(bounds: Bounds<DevicePixels>) -> RECT {
    RECT {
        left: bounds.left().0,
        top: bounds.top().0,
        right: bounds.right().0,
        bottom: bounds.bottom().0,
    }
}

fn rect_bounds(rect: RECT) -> Bounds<DevicePixels> {
    Bounds::from_corners(
        point(DevicePixels(rect.left), DevicePixels(rect.top)),
        point(DevicePixels(rect.right), DevicePixels(rect.bottom)),
    )
}

/// The display ID locates the maximized or fullscreen HWND, not necessarily
/// its restore frame. Logical coordinates can overlap at different scales;
/// prefer the target display, then the first matching monitor in enumeration order.
fn restore_bounds(
    target: WindowsDisplay,
    bounds: WindowBounds,
) -> (WindowsDisplay, Bounds<DevicePixels>) {
    let requested = bounds.get_bounds();
    if target.check_given_bounds(requested) {
        return (target, requested.to_device_pixels(target.scale_factor()));
    }
    if matches!(
        bounds,
        WindowBounds::Maximized(_) | WindowBounds::Fullscreen(_)
    ) && let Some(display) = available_monitors()
        .into_iter()
        .filter_map(|monitor| WindowsDisplay::new(WindowsDisplay::display_id_for_monitor(monitor)))
        .find(|display| display.check_given_bounds(requested))
    {
        return (display, requested.to_device_pixels(display.scale_factor()));
    }
    (
        target,
        target
            .default_bounds()
            .to_device_pixels(target.scale_factor()),
    )
}

fn system_backdrop(
    previous: WindowBackgroundAppearance,
    next: WindowBackgroundAppearance,
) -> Option<DWM_SYSTEMBACKDROP_TYPE> {
    use WindowBackgroundAppearance::*;

    match next {
        MicaBackdrop => Some(DWMSBT_MAINWINDOW),
        MicaAltBackdrop => Some(DWMSBT_TABBEDWINDOW),
        // The accent policy doesn't clear a system backdrop. Leave DWM's default
        // alone until the window has used Mica.
        Opaque | Transparent | Blurred => match previous {
            MicaBackdrop | MicaAltBackdrop => Some(DWMSBT_NONE),
            Opaque | Transparent | Blurred => None,
        },
    }
}

fn apply_background_appearance(
    hwnd: HWND,
    build_number: u32,
    current: &Cell<WindowBackgroundAppearance>,
    next: WindowBackgroundAppearance,
) -> Result<()> {
    use WindowBackgroundAppearance::{Blurred, MicaAltBackdrop, MicaBackdrop, Opaque, Transparent};

    if build_number >= 22621
        && let Some(backdrop) = system_backdrop(current.get(), next)
    {
        // SAFETY: DWM reads one DWM_SYSTEMBACKDROP_TYPE for the duration of the call.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const backdrop).cast(),
                std::mem::size_of_val(&backdrop) as u32,
            )?;
        }
    }

    current.set(next);
    match next {
        Opaque => set_window_composition_attribute(hwnd, build_number, None, 0),
        Transparent => set_window_composition_attribute(hwnd, build_number, None, 2),
        Blurred => set_window_composition_attribute(hwnd, build_number, Some((0, 0, 0, 0)), 4),
        MicaBackdrop | MicaAltBackdrop => {}
    }
    Ok(())
}

fn visible_frame_thickness(hwnd: HWND) -> Result<i32> {
    let mut thickness = 0u32;
    // SAFETY: The attribute writes a UINT into the supplied buffer.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_VISIBLE_FRAME_BORDER_THICKNESS,
            (&raw mut thickness).cast(),
            std::mem::size_of_val(&thickness) as u32,
        )?;
    }
    Ok(thickness as i32)
}

fn visible_frame_rect(hwnd: HWND) -> Result<RECT> {
    let mut frame = RECT::default();
    // SAFETY: The attribute writes a RECT into the supplied buffer of that size.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            std::mem::size_of::<RECT>() as u32,
        )?;
    }
    Ok(frame)
}

/// Pop-ups are created as overlapped windows, which Windows 11 outlines with its window border.
fn hide_dwm_border(hwnd: HWND, windows_build_number: u32) {
    // DWMWA_BORDER_COLOR is available only on Windows 11 (build 22000) or later
    if windows_build_number < 22000 {
        return;
    }

    let color = DWMWA_COLOR_NONE;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const _ as *const _,
            std::mem::size_of_val(&color) as u32,
        )
        .log_err();
    }
}

fn set_window_composition_attribute(
    hwnd: HWND,
    windows_build_number: u32,
    color: Option<Color>,
    state: u32,
) {
    if windows_build_number < 17763 {
        return;
    }

    unsafe {
        type SetWindowCompositionAttributeType =
            unsafe extern "system" fn(HWND, *mut WINDOWCOMPOSITIONATTRIBDATA) -> BOOL;
        let module_name = PCSTR::from_raw(c"user32.dll".as_ptr() as *const u8);
        if let Some(user32) = GetModuleHandleA(module_name)
            .context("Unable to get user32.dll handle")
            .log_err()
        {
            let func_name = PCSTR::from_raw(c"SetWindowCompositionAttribute".as_ptr() as *const u8);
            let Some(raw_set_window_composition_attribute) = GetProcAddress(user32, func_name)
            else {
                return;
            };
            let set_window_composition_attribute: SetWindowCompositionAttributeType =
                std::mem::transmute(raw_set_window_composition_attribute);
            let mut color = color.unwrap_or_default();
            let is_acrylic = state == 4;
            if is_acrylic && color.3 == 0 {
                color.3 = 1;
            }
            let accent = AccentPolicy {
                accent_state: state,
                accent_flags: if is_acrylic { 0 } else { 2 },
                gradient_color: (color.0 as u32)
                    | ((color.1 as u32) << 8)
                    | ((color.2 as u32) << 16)
                    | ((color.3 as u32) << 24),
                animation_id: 0,
            };
            let mut data = WINDOWCOMPOSITIONATTRIBDATA {
                attrib: 0x13,
                pv_data: &accent as *const _ as *mut _,
                cb_data: std::mem::size_of::<AccentPolicy>(),
            };
            let _ = set_window_composition_attribute(hwnd, &mut data as *mut _ as _);
        }
    }
}

// When the platform title bar is hidden, Windows may think that our application is meant to appear 'fullscreen'
// and will stop the taskbar from appearing on top of our window. Prevent this.
// https://devblogs.microsoft.com/oldnewthing/20250522-00/?p=111211
fn set_non_rude_hwnd(hwnd: HWND, non_rude: bool) {
    if non_rude {
        unsafe { SetPropW(hwnd, w!("NonRudeHWND"), Some(HANDLE(1 as _))) }.log_err();
    } else {
        unsafe { RemovePropW(hwnd, w!("NonRudeHWND")) }.log_err();
    }
}

/// Whether the window's contents can reach the screen: it's shown, not
/// minimized, and not cloaked by DWM, which hides windows on other virtual
/// desktops without changing their visible state.
fn is_window_presentable(hwnd: HWND) -> bool {
    is_shown_and_not_minimized(hwnd) && !is_cloaked(hwnd)
}

fn is_shown_and_not_minimized(hwnd: HWND) -> bool {
    // SAFETY: These queries take a window handle and no pointers.
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() }
}

fn is_cloaked(hwnd: HWND) -> bool {
    window_cloaked(hwnd).unwrap_or(false)
}

fn window_cloaked(hwnd: HWND) -> Option<bool> {
    let mut cloaked = 0u32;
    // SAFETY: DWMWA_CLOAKED writes a DWORD into the supplied buffer.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    }
    .ok()
    .map(|()| cloaked != 0)
}
