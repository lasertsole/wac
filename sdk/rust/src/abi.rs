//! Flat ABI import layer.
//!
//! In wasm the symbols are imported from module `wac` exactly as described in
//! `sdk/ABI.md`. On native targets the same symbols are backed by an in-process
//! mock so SDK tests can run without wasmtime.

// The native mock exports the same C ABI as the wasm imports; raw pointer
// safety is guaranteed by the SDK wrappers that construct `(ptr, len)` pairs.
#![allow(clippy::missing_safety_doc)]

#[cfg(target_arch = "wasm32")]
pub(crate) type Ptr = u32;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Ptr = usize;

#[cfg(target_arch = "wasm32")]
pub(crate) mod raw {
    #[link(wasm_import_module = "wac")]
    unsafe extern "C" {
        #[link_name = "log"]
        fn wac_log(ptr: u32, len: u32);
        #[link_name = "resource_new"]
        fn wac_resource_new(ptr: u32, len: u32) -> u32;
        #[link_name = "resource_len"]
        fn wac_resource_len(handle: u32) -> u32;
        #[link_name = "resource_read"]
        fn wac_resource_read(handle: u32, out_ptr: u32) -> u32;
        #[link_name = "resource_drop"]
        fn wac_resource_drop(handle: u32) -> u32;
        #[link_name = "ring_write"]
        fn wac_ring_write(ptr: u32, len: u32) -> u32;
        #[link_name = "ring_read"]
        fn wac_ring_read(out_ptr: u32, max: u32) -> u32;
        #[link_name = "provide"]
        fn wac_provide(name_ptr: u32, name_len: u32, fn_ptr: u32, fn_len: u32) -> u32;
        #[link_name = "get"]
        fn wac_get(name_ptr: u32, name_len: u32) -> u32;
        #[link_name = "call"]
        fn wac_call(service: u32, arg: u32) -> u32;
        #[link_name = "effect"]
        fn wac_effect(fn_ptr: u32, fn_len: u32) -> u32;
        #[link_name = "on"]
        fn wac_on(ev_ptr: u32, ev_len: u32, fn_ptr: u32, fn_len: u32) -> u32;
        #[link_name = "emit"]
        fn wac_emit(ev_ptr: u32, ev_len: u32, arg: u32);
    }

    pub(crate) unsafe fn log(ptr: u32, len: u32) {
        wac_log(ptr, len)
    }
    pub(crate) unsafe fn resource_new(ptr: u32, len: u32) -> u32 {
        wac_resource_new(ptr, len)
    }
    pub(crate) unsafe fn resource_len(handle: u32) -> u32 {
        wac_resource_len(handle)
    }
    pub(crate) unsafe fn resource_read(handle: u32, out_ptr: u32) -> u32 {
        wac_resource_read(handle, out_ptr)
    }
    pub(crate) unsafe fn resource_drop(handle: u32) -> u32 {
        wac_resource_drop(handle)
    }
    pub(crate) unsafe fn ring_write(ptr: u32, len: u32) -> u32 {
        wac_ring_write(ptr, len)
    }
    pub(crate) unsafe fn ring_read(out_ptr: u32, max: u32) -> u32 {
        wac_ring_read(out_ptr, max)
    }
    pub(crate) unsafe fn provide(a: u32, b: u32, c: u32, d: u32) -> u32 {
        wac_provide(a, b, c, d)
    }
    pub(crate) unsafe fn get(a: u32, b: u32) -> u32 {
        wac_get(a, b)
    }
    pub(crate) unsafe fn call(a: u32, b: u32) -> u32 {
        wac_call(a, b)
    }
    pub(crate) unsafe fn effect(a: u32, b: u32) -> u32 {
        wac_effect(a, b)
    }
    pub(crate) unsafe fn on(a: u32, b: u32, c: u32, d: u32) -> u32 {
        wac_on(a, b, c, d)
    }
    pub(crate) unsafe fn emit(a: u32, b: u32, c: u32) {
        wac_emit(a, b, c)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod mock {
    use super::Ptr;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Clone, Debug, Default)]
    pub struct Call {
        pub name: &'static str,
        pub args: Vec<u32>,
        pub text: Vec<String>,
        pub bytes: Vec<u8>,
    }

    #[derive(Default)]
    struct State {
        calls: Vec<Call>,
        results: HashMap<&'static str, u32>,
        resources: HashMap<u32, Vec<u8>>,
        ring: Vec<u8>,
        next_handle: u32,
    }

    fn state() -> std::sync::MutexGuard<'static, State> {
        static STATE: std::sync::OnceLock<Mutex<State>> = std::sync::OnceLock::new();
        STATE
            .get_or_init(|| {
                Mutex::new(State {
                    calls: Vec::new(),
                    results: HashMap::new(),
                    resources: HashMap::new(),
                    ring: Vec::new(),
                    next_handle: 1,
                })
            })
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn reset() {
        let mut s = state();
        s.calls.clear();
        s.results.clear();
        s.resources.clear();
        s.ring.clear();
        s.next_handle = 1;
    }

    pub fn calls() -> Vec<Call> {
        state().calls.clone()
    }

    pub fn set_result(name: &'static str, value: u32) {
        state().results.insert(name, value);
    }

    pub fn set_resource(handle: u32, bytes: Vec<u8>) {
        state().resources.insert(handle, bytes);
    }

    fn result(name: &'static str, default: u32) -> u32 {
        state().results.get(name).copied().unwrap_or(default)
    }

    unsafe fn bytes(ptr: Ptr, len: u32) -> Vec<u8> {
        if len == 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(ptr as *const u8, len as usize).to_vec()
    }

    unsafe fn text(ptr: Ptr, len: u32) -> String {
        String::from_utf8_lossy(&bytes(ptr, len)).into_owned()
    }

    unsafe fn write(ptr: Ptr, data: &[u8]) {
        if !data.is_empty() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
        }
    }

    macro_rules! record {
        ($name:expr, $args:expr, $text:expr) => {{
            let mut call = Call {
                name: $name,
                args: $args,
                text: $text,
                bytes: Vec::new(),
            };
            state().calls.push(std::mem::take(&mut call));
        }};
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_log(ptr: Ptr, len: u32) {
        record!("log", vec![ptr as u32, len], vec![text(ptr, len)]);
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_resource_new(ptr: Ptr, len: u32) -> u32 {
        let data = bytes(ptr, len);
        let mut s = state();
        let h = s.next_handle;
        s.next_handle += 1;
        s.resources.insert(h, data.clone());
        s.calls.push(Call {
            name: "resource_new",
            args: vec![ptr as u32, len],
            text: Vec::new(),
            bytes: data,
        });
        drop(s);
        result("resource_new", h)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_resource_len(handle: u32) -> u32 {
        let len = state()
            .resources
            .get(&handle)
            .map(|b| b.len() as u32)
            .unwrap_or(0);
        record!("resource_len", vec![handle], Vec::new());
        result("resource_len", len)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_resource_read(handle: u32, out_ptr: Ptr) -> u32 {
        let data = state().resources.get(&handle).cloned().unwrap_or_default();
        write(out_ptr, &data);
        let mut call = Call {
            name: "resource_read",
            args: vec![handle, out_ptr as u32],
            text: Vec::new(),
            bytes: data.clone(),
        };
        state().calls.push(std::mem::take(&mut call));
        result("resource_read", data.len() as u32)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_resource_drop(handle: u32) -> u32 {
        let removed = state().resources.remove(&handle).is_some() as u32;
        record!("resource_drop", vec![handle], Vec::new());
        result("resource_drop", removed)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_ring_write(ptr: Ptr, len: u32) -> u32 {
        let data = bytes(ptr, len);
        state().ring.extend_from_slice(&data);
        let mut call = Call {
            name: "ring_write",
            args: vec![ptr as u32, len],
            text: Vec::new(),
            bytes: data.clone(),
        };
        state().calls.push(std::mem::take(&mut call));
        result("ring_write", data.len() as u32)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_ring_read(out_ptr: Ptr, max: u32) -> u32 {
        let data = {
            let mut s = state();
            let n = (max as usize).min(s.ring.len());
            let data = s.ring[..n].to_vec();
            s.ring.drain(..n);
            data
        };
        write(out_ptr, &data);
        let mut call = Call {
            name: "ring_read",
            args: vec![out_ptr as u32, max],
            text: Vec::new(),
            bytes: data.clone(),
        };
        state().calls.push(std::mem::take(&mut call));
        result("ring_read", data.len() as u32)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_provide(
        name_ptr: Ptr,
        name_len: u32,
        fn_ptr: Ptr,
        fn_len: u32,
    ) -> u32 {
        record!(
            "provide",
            vec![name_ptr as u32, name_len, fn_ptr as u32, fn_len],
            vec![text(name_ptr, name_len), text(fn_ptr, fn_len)]
        );
        result("provide", 1)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_get(name_ptr: Ptr, name_len: u32) -> u32 {
        record!(
            "get",
            vec![name_ptr as u32, name_len],
            vec![text(name_ptr, name_len)]
        );
        result("get", 0)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_call(service: u32, arg: u32) -> u32 {
        record!("call", vec![service, arg], Vec::new());
        result("call", service + arg)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_effect(fn_ptr: Ptr, fn_len: u32) -> u32 {
        record!(
            "effect",
            vec![fn_ptr as u32, fn_len],
            vec![text(fn_ptr, fn_len)]
        );
        result("effect", 0)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_on(ev_ptr: Ptr, ev_len: u32, fn_ptr: Ptr, fn_len: u32) -> u32 {
        record!(
            "on",
            vec![ev_ptr as u32, ev_len, fn_ptr as u32, fn_len],
            vec![text(ev_ptr, ev_len), text(fn_ptr, fn_len)]
        );
        result("on", 0)
    }

    #[no_mangle]
    pub unsafe extern "C" fn wac_emit(ev_ptr: Ptr, ev_len: u32, arg: u32) {
        record!(
            "emit",
            vec![ev_ptr as u32, ev_len, arg],
            vec![text(ev_ptr, ev_len)]
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod raw {
    pub(crate) use super::mock::{
        wac_call, wac_effect, wac_emit, wac_get, wac_log, wac_on, wac_provide, wac_resource_drop,
        wac_resource_len, wac_resource_new, wac_resource_read, wac_ring_read, wac_ring_write,
    };
    use super::Ptr;

    pub(crate) unsafe fn log(ptr: Ptr, len: u32) {
        wac_log(ptr, len)
    }
    pub(crate) unsafe fn resource_new(ptr: Ptr, len: u32) -> u32 {
        wac_resource_new(ptr, len)
    }
    pub(crate) unsafe fn resource_len(handle: u32) -> u32 {
        wac_resource_len(handle)
    }
    pub(crate) unsafe fn resource_read(handle: u32, out_ptr: Ptr) -> u32 {
        wac_resource_read(handle, out_ptr)
    }
    pub(crate) unsafe fn resource_drop(handle: u32) -> u32 {
        wac_resource_drop(handle)
    }
    pub(crate) unsafe fn ring_write(ptr: Ptr, len: u32) -> u32 {
        wac_ring_write(ptr, len)
    }
    pub(crate) unsafe fn ring_read(out_ptr: Ptr, max: u32) -> u32 {
        wac_ring_read(out_ptr, max)
    }
    pub(crate) unsafe fn provide(a: Ptr, b: u32, c: Ptr, d: u32) -> u32 {
        wac_provide(a, b, c, d)
    }
    pub(crate) unsafe fn get(a: Ptr, b: u32) -> u32 {
        wac_get(a, b)
    }
    pub(crate) unsafe fn call(a: u32, b: u32) -> u32 {
        wac_call(a, b)
    }
    pub(crate) unsafe fn effect(a: Ptr, b: u32) -> u32 {
        wac_effect(a, b)
    }
    pub(crate) unsafe fn on(a: Ptr, b: u32, c: Ptr, d: u32) -> u32 {
        wac_on(a, b, c, d)
    }
    pub(crate) unsafe fn emit(a: Ptr, b: u32, c: u32) {
        wac_emit(a, b, c)
    }
}

pub(crate) use raw as host;
