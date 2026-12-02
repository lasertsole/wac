//! wac-host — wasmtime host for the wac plugin orchestrator.
//!
//! Loads WASM modules as Cordis-equivalent plugins, injects host functions,
//! and provides the copy-avoidance channels required for fast cross-plugin
//! communication. Each plugin is ONE wasm module; cross-plugin service calls
//! are bridged through the host so wasm functions can call other wasm functions.

pub mod channel;
pub mod engine;
pub mod host;
pub mod manifest;

pub use channel::{BatchQueue, Handle, ResourceTable, SharedRing, StreamChannel};
pub use engine::{build_engine, precompile, EngineOptions};
pub use host::{
    add_host_functions, is_wasm_module, HostState, InstanceMap, InstanceRegistry, PluginInstance,
    WasmPlugin, WasmService,
};
pub use manifest::{GroupEntry, Manifest, PluginEntry};
