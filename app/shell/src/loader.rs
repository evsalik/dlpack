//! Links Microsoft's static WebView2 loader into a windows-gnu program (feature `static-loader`), so that no
//! WebView2Loader.dll ships beside it. That library is built with MSVC: what it takes from the MSVC runtime is given
//! here, and build.rs adds the library itself. Microsoft supports this library with MSVC only, so it has to be tried
//! again after a new version of webview2-com-sys or of the Rust toolchain.
use core::ffi::c_void;
use std::sync::{Condvar, Mutex};

core::arch::global_asm!(
    ".section .data",
    ".p2align 3",
    ".globl __security_cookie",
    "__security_cookie:",
    ".quad 0x00002B992DDFA232",
    ".globl __guard_dispatch_icall_fptr",
    "__guard_dispatch_icall_fptr:",
    ".quad 2f",
    ".globl \"?nothrow@std@@3Unothrow_t@1@B\"",
    "\"?nothrow@std@@3Unothrow_t@1@B\":",
    ".byte 0",
    ".section .tls$,\"dw\"",
    ".p2align 2",
    ".globl _Init_thread_epoch",
    "_Init_thread_epoch:",
    // never raised: every first-use check then goes through _Init_thread_header
    ".long 0x80000000",
    ".section .text",
    "2:",
    "jmp rax",
    ".globl __security_check_cookie",
    "__security_check_cookie:",
    "cmp rcx, qword ptr [rip + __security_cookie]",
    "jne 3f",
    "ret",
    "3:",
    "ud2",
);

// The guard of a function-local static: 0 not started, -1 running, 1 done.
static ONCE: Mutex<()> = Mutex::new(());
static DONE: Condvar = Condvar::new();

#[unsafe(no_mangle)]
unsafe extern "system" fn _Init_thread_header(once: *mut i32) {
    let mut lock = ONCE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        // SAFETY: `once` is the loader's guard variable, only touched under this lock.
        match unsafe { once.read_volatile() } {
            0 => return unsafe { once.write_volatile(-1) },
            -1 => lock = DONE.wait(lock).unwrap_or_else(|e| e.into_inner()),
            _ => return,
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn _Init_thread_footer(once: *mut i32) {
    let _lock = ONCE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: as above.
    unsafe { once.write_volatile(1) };
    DONE.notify_all();
}

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(memory: *mut c_void);
}

// operator new(size_t, nothrow_t), new[](size_t) and the two deletes
#[unsafe(export_name = "??2@YAPEAX_KAEBUnothrow_t@std@@@Z")]
unsafe extern "system" fn new_nothrow(size: usize, _: *const c_void) -> *mut c_void {
    unsafe { malloc(size.max(1)) }
}

#[unsafe(export_name = "??_U@YAPEAX_K@Z")]
unsafe extern "system" fn new_array(size: usize) -> *mut c_void {
    let memory = unsafe { malloc(size.max(1)) };
    if memory.is_null() {
        std::process::abort();
    }
    memory
}

#[unsafe(export_name = "??3@YAXPEAX_K@Z")]
unsafe extern "system" fn delete_sized(memory: *mut c_void, _: usize) {
    unsafe { free(memory) }
}

#[unsafe(export_name = "??_V@YAXPEAX@Z")]
unsafe extern "system" fn delete_array(memory: *mut c_void) {
    unsafe { free(memory) }
}

// The Rust bindings declare these as imports from WebView2Loader.dll. Giving the import slots here, filled with the
// static functions, leaves nothing to take from the DLL.
macro_rules! import_slot {
    ($($slot:ident = $function:ident),* $(,)?) => {$(
        core::arch::global_asm!(
            ".section .data",
            ".p2align 3",
            concat!(".globl __imp_", stringify!($function)),
            concat!("__imp_", stringify!($function), ":"),
            concat!(".quad ", stringify!($function)),
        );
    )*};
}
import_slot!(
    a = CompareBrowserVersions,
    b = CreateCoreWebView2Environment,
    c = CreateCoreWebView2EnvironmentWithOptions,
    d = GetAvailableCoreWebView2BrowserVersionString,
    e = GetAvailableCoreWebView2BrowserVersionStringWithOptions,
);
