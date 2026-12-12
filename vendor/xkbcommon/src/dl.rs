//! Gitust's change to this crate: the C functions are looked up with dlopen
//! and dlsym on first use instead of being linked, so a program using it
//! starts on systems without libxkbcommon-x11 (or libxkbcommon) and fails only
//! if it actually needs them. Each function keeps its name and signature, but
//! is a Rust `unsafe fn` that calls through the looked-up pointer.

use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicPtr, Ordering};

/// Opens `lib` (once, kept in `handle`) and looks up `name`. Both are
/// NUL-terminated. Panics if either is missing: the caller has no way on.
pub(crate) fn symbol(lib: &'static str, handle: &AtomicPtr<c_void>, name: &'static str) -> *mut c_void {
    let lib = CStr::from_bytes_with_nul(lib.as_bytes()).expect("NUL-terminated library name");
    let name = CStr::from_bytes_with_nul(name.as_bytes()).expect("NUL-terminated symbol name");
    let mut h = handle.load(Ordering::Acquire);
    if h.is_null() {
        // SAFETY: lib is a valid C string. A library already loaded under this
        // soname (say, by the AppImage's startup code) is the one returned.
        h = unsafe { libc::dlopen(lib.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) };
        if h.is_null() {
            panic!("couldn't load {}: {}", lib.to_string_lossy(), last_error());
        }
        handle.store(h, Ordering::Release);
    }
    // SAFETY: h is a live handle and name a valid C string.
    let sym = unsafe { libc::dlsym(h, name.as_ptr()) };
    if sym.is_null() {
        panic!("{} has no {}: {}", lib.to_string_lossy(), name.to_string_lossy(), last_error());
    }
    sym
}

fn last_error() -> String {
    // SAFETY: dlerror returns null or a C string valid until the next dl call.
    let e: *const c_char = unsafe { libc::dlerror() };
    if e.is_null() {
        "unknown error".into()
    } else {
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

/// Turns `pub fn name(args) -> ret;` declarations into functions that call
/// the C function of that name in `lib`, looked up on first call.
macro_rules! dl_functions {
    (
        lib = $lib:literal;
        $(
            $(#[$meta:meta])*
            pub fn $name:ident ( $( $arg:ident : $ty:ty ),* $(,)? ) $( -> $ret:ty )? ;
        )*
    ) => {
        static DL_LIBRARY: ::std::sync::atomic::AtomicPtr<::std::ffi::c_void> =
            ::std::sync::atomic::AtomicPtr::new(::std::ptr::null_mut());
        $(
            $(#[$meta])*
            #[allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
            pub unsafe fn $name( $( $arg : $ty ),* ) $( -> $ret )? {
                static SYMBOL: ::std::sync::atomic::AtomicPtr<::std::ffi::c_void> =
                    ::std::sync::atomic::AtomicPtr::new(::std::ptr::null_mut());
                let mut p = SYMBOL.load(::std::sync::atomic::Ordering::Relaxed);
                if p.is_null() {
                    p = $crate::dl::symbol(
                        concat!($lib, "\0"),
                        &DL_LIBRARY,
                        concat!(stringify!($name), "\0"),
                    );
                    SYMBOL.store(p, ::std::sync::atomic::Ordering::Relaxed);
                }
                // SAFETY: p is the C function declared here, with this signature.
                let f = ::std::mem::transmute::<*mut ::std::ffi::c_void, unsafe extern "C" fn( $( $ty ),* ) $( -> $ret )?>(p);
                f( $( $arg ),* )
            }
        )*
    };
}
