//! Windows' own window for picking a folder, as app 1.3.x opened it: in the game's folder as far as it is
//! known, and with a title that says which folder is meant. GPUI's own takes neither.

use std::future::Future;
use std::path::PathBuf;

use dlpack_kit::gpui::App;

use crate::win::Handle;

/// Opens it over this window, at `from`. A folder that is gone is no trouble: Windows then opens it where it
/// was the last time. None when nothing was picked.
#[cfg(windows)]
pub fn folder(
    hwnd: Handle,
    from: Option<PathBuf>,
    _cx: &App,
) -> impl Future<Output = Option<PathBuf>> + use<> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title(dlpack_words::t(
        "Pick the Deadlock folder (the one that contains the \"game\" folder)",
    ));
    if let Some(over) = over::Over::new(hwnd) {
        dialog = dialog.set_parent(&over);
    }
    if let Some(from) = from {
        dialog = dialog.set_directory(from);
    }
    // it runs on a thread of its own, this window goes on being drawn meanwhile
    let picked = dialog.pick_folder();
    async move { picked.await.map(|folder| folder.path().to_path_buf()) }
}

/// For trying the window out: the desktop's own, wherever that begins.
#[cfg(not(windows))]
pub fn folder(
    _hwnd: Handle,
    _from: Option<PathBuf>,
    cx: &App,
) -> impl Future<Output = Option<PathBuf>> + use<> {
    let picked = cx.prompt_for_paths(dlpack_kit::gpui::PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    async move { picked.await.ok().and_then(Result::ok).flatten()?.pop() }
}

#[cfg(windows)]
mod over {
    use std::num::NonZeroIsize;

    use raw_window_handle::{
        DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, Win32WindowHandle,
        WindowHandle,
    };

    use crate::win::Handle;

    /// The window the other one opens over: it takes no press until that one is shut.
    pub struct Over(NonZeroIsize);

    impl Over {
        pub fn new(hwnd: Handle) -> Option<Over> {
            NonZeroIsize::new(hwnd).map(Over)
        }
    }

    impl HasWindowHandle for Over {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let window = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
            // SAFETY: the program's one window, which lives as long as the program.
            Ok(unsafe { WindowHandle::borrow_raw(window) })
        }
    }

    impl HasDisplayHandle for Over {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            Ok(DisplayHandle::windows())
        }
    }
}
