//! Rust provider plugin built with the wac Flat ABI SDK.
//!
//! Build:
//!   cargo build --manifest-path sdk/rust/Cargo.toml \
//!     --target wasm32-unknown-unknown --example provider
//!
//! The resulting module exports `apply`, `dispose`, `do_search` and `cleanup`.

#[no_mangle]
pub extern "C" fn apply() -> i32 {
    wac_sdk::provide("web_search", "do_search");
    wac_sdk::effect("cleanup");
    wac_sdk::log("rust-sdk-provider-online");
    0
}

#[no_mangle]
pub extern "C" fn dispose() -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn do_search(arg_handle: u32) -> u32 {
    let query = wac_sdk::resource_read_to_vec(arg_handle);
    let msg = format!("rust-sdk got {} query bytes", query.len());
    wac_sdk::log(&msg);
    wac_sdk::resource_new_str("result:from-rust-sdk")
}

#[no_mangle]
pub extern "C" fn cleanup() {
    wac_sdk::log("rust-sdk-cleanup");
}
