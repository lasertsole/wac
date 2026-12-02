//! Rust SDK for the wac Flat ABI.
//!
//! Every call maps to a `wac.*` import defined in `sdk/ABI.md`. Only integer
//! handles and UTF-8 `(ptr, len)` pairs cross the wasm boundary.

mod abi;

#[cfg(not(target_arch = "wasm32"))]
pub use abi::mock;

/// Write a diagnostic message to the host trace.
pub fn log(message: &str) {
    unsafe { abi::host::log(message.as_ptr() as abi::Ptr, message.len() as u32) }
}

/// Wrap bytes in a host resource handle. `0` means failure.
pub fn resource_new(bytes: &[u8]) -> u32 {
    unsafe { abi::host::resource_new(bytes.as_ptr() as abi::Ptr, bytes.len() as u32) }
}

/// Convenience wrapper for UTF-8 payloads.
pub fn resource_new_str(value: &str) -> u32 {
    resource_new(value.as_bytes())
}

/// Return the byte length of a resource handle.
pub fn resource_len(handle: u32) -> u32 {
    unsafe { abi::host::resource_len(handle) }
}

/// Copy a resource into the caller's buffer. Returns the number of bytes written.
///
/// The host writes the whole payload, so the buffer must be at least
/// `resource_len(handle)` bytes long.
pub fn resource_read_into(handle: u32, out: &mut [u8]) -> u32 {
    unsafe { abi::host::resource_read(handle, out.as_mut_ptr() as abi::Ptr) }
}

/// Allocate an owned buffer and read a resource into it.
pub fn resource_read_to_vec(handle: u32) -> Vec<u8> {
    let len = resource_len(handle) as usize;
    let mut buf = vec![0u8; len];
    let n = resource_read_into(handle, &mut buf) as usize;
    buf.truncate(n.min(len));
    buf
}

/// Release a resource handle.
pub fn resource_drop(handle: u32) -> u32 {
    unsafe { abi::host::resource_drop(handle) }
}

/// Write bytes to the shared ring buffer.
pub fn ring_write(bytes: &[u8]) -> u32 {
    unsafe { abi::host::ring_write(bytes.as_ptr() as abi::Ptr, bytes.len() as u32) }
}

/// Read at most `out.len()` bytes from the shared ring buffer.
pub fn ring_read_into(out: &mut [u8]) -> u32 {
    unsafe { abi::host::ring_read(out.as_mut_ptr() as abi::Ptr, out.len() as u32) }
}

/// Register an exported function as a callable service.
///
/// This is the exact mapping of `ctx.provide(name, impl)`: `export_fn` must be
/// an exported WASM function with signature `(arg_handle: u32) -> u32`.
pub fn provide(name: &str, export_fn: &str) -> u32 {
    unsafe {
        abi::host::provide(
            name.as_ptr() as abi::Ptr,
            name.len() as u32,
            export_fn.as_ptr() as abi::Ptr,
            export_fn.len() as u32,
        )
    }
}

/// Resolve an injected service. `0` means the dependency is not ready.
pub fn get(name: &str) -> u32 {
    unsafe { abi::host::get(name.as_ptr() as abi::Ptr, name.len() as u32) }
}

/// Call a service in the provider plugin's Store.
pub fn call(service: u32, arg_handle: u32) -> u32 {
    unsafe { abi::host::call(service, arg_handle) }
}

/// Register a cleanup export. It is invoked when the plugin is unloaded.
pub fn effect(cleanup_export: &str) -> u32 {
    unsafe {
        abi::host::effect(
            cleanup_export.as_ptr() as abi::Ptr,
            cleanup_export.len() as u32,
        )
    }
}

/// Subscribe an exported function to an event.
pub fn on(event: &str, handler_export: &str) -> u32 {
    unsafe {
        abi::host::on(
            event.as_ptr() as abi::Ptr,
            event.len() as u32,
            handler_export.as_ptr() as abi::Ptr,
            handler_export.len() as u32,
        )
    }
}

/// Emit a payload handle on an event.
pub fn emit(event: &str, arg_handle: u32) {
    unsafe { abi::host::emit(event.as_ptr() as abi::Ptr, event.len() as u32, arg_handle) }
}
