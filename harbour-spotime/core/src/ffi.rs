// SPDX-License-Identifier: GPL-3.0-only
//! C ABI consumed by the Qt bridge (`bridge/`). Header: `core/include/spotime_core.h`.
//! Message protocol: docs/ffi.md.
//!
//! Rules: plain data only across the boundary. Strings returned to C are owned by Rust and must be
//! released with [`spotime_string_free`]. Callbacks run on the core thread.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};

use crate::{app::StartConfig, runtime::CoreHandle};

fn into_c_string(s: String) -> *mut c_char {
    // Our strings never contain interior NULs; fall back to an empty string rather than panic.
    CString::new(s).unwrap_or_default().into_raw()
}

/// Returns the core version. Free with `spotime_string_free`.
#[unsafe(no_mangle)]
pub extern "C" fn spotime_core_version() -> *mut c_char {
    into_c_string(crate::VERSION.to_owned())
}

/// A log line from the bridge (Qt warnings, QML errors), into the core's outputs. `level`:
/// "debug", "info" or anything else for warning. Safe to call at any time.
///
/// # Safety
/// `level` and `message` must be valid C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_core_log(level: *const c_char, message: *const c_char) {
    if level.is_null() || message.is_null() {
        return;
    }
    // SAFETY: caller contract.
    let (level, message) = unsafe { (CStr::from_ptr(level), CStr::from_ptr(message)) };
    crate::runtime::log_bridge(
        level.to_str().unwrap_or("warn"),
        message.to_str().unwrap_or_default(),
    );
}

/// Releases a string previously returned by this library. Passing NULL is a no-op.
///
/// # Safety
/// `s` must be NULL or a pointer obtained from this library that was not freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: guaranteed by the caller contract above.
        drop(unsafe { CString::from_raw(s) });
    }
}

/// Callback receiving one NUL-terminated UTF-8 JSON message. The string is only valid during the
/// call. Called on the core thread.
pub type SpotimeEventCallback = extern "C" fn(user_data: *mut c_void, json: *const c_char);

struct Callback {
    f: SpotimeEventCallback,
    user_data: *mut c_void,
}
// SAFETY: the bridge guarantees `user_data` may be used from the core thread until
// `spotime_core_stop` returns (it only posts queued events to the GUI thread).
unsafe impl Send for Callback {}
impl Callback {
    fn call(&self, message: &CStr) {
        (self.f)(self.user_data, message.as_ptr());
    }
}

/// Opaque core handle.
pub struct SpotimeCore(CoreHandle);

/// Start the core thread.
///
/// `config_json`: see `StartConfig` / docs/ffi.md. Returns NULL on invalid arguments.
///
/// # Safety
/// `config_json` must be a valid C string, `callback`/`user_data` valid until
/// `spotime_core_stop` returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_core_start(
    config_json: *const c_char,
    callback: SpotimeEventCallback,
    user_data: *mut c_void,
) -> *mut SpotimeCore {
    if config_json.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: caller contract.
    let config = unsafe { CStr::from_ptr(config_json) };
    let Ok(config) = config
        .to_str()
        .map_err(|_| ())
        .and_then(|s| serde_json::from_str::<StartConfig>(s).map_err(|_| ()))
    else {
        return std::ptr::null_mut();
    };
    crate::runtime::init_logging(config.log_level.as_deref().unwrap_or("warn"));
    let callback = Callback {
        f: callback,
        user_data,
    };
    let emit = Box::new(move |message: String| {
        callback.call(&CString::new(message).unwrap_or_default());
    });
    match CoreHandle::start(config, emit) {
        Ok(handle) => Box::into_raw(Box::new(SpotimeCore(handle))),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Queue a JSON request. Never blocks.
///
/// # Safety
/// `core` must come from `spotime_core_start`, `request_json` must be a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_core_send(core: *mut SpotimeCore, request_json: *const c_char) {
    if core.is_null() || request_json.is_null() {
        return;
    }
    // SAFETY: caller contract.
    let (core, request) = unsafe { (&*core, CStr::from_ptr(request_json)) };
    if let Ok(request) = request.to_str() {
        core.0.send(request.to_owned());
    }
}

/// Blocks until the core thread has stopped; no callbacks after it returns.
///
/// # Safety
/// `core` must come from `spotime_core_start` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_core_stop(core: *mut SpotimeCore) {
    if !core.is_null() {
        // SAFETY: caller contract.
        drop(unsafe { Box::from_raw(core) });
    }
}

/// For the end of the process: waits a few seconds at most. True: as `spotime_core_stop`. False:
/// the core thread still runs and can still call back, so keep `user_data` and leave with `_exit`.
///
/// # Safety
/// `core` must come from `spotime_core_start` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spotime_core_quit(core: *mut SpotimeCore) -> bool {
    if core.is_null() {
        return true;
    }
    // SAFETY: caller contract.
    let core = unsafe { Box::from_raw(core) };
    core.0.quit()
}
