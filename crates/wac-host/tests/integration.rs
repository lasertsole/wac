//! End-to-end: real WASM modules wired by wac-core's Cordis semantics.
//!
//! This test proves the CORRECT mapping:
//!   - one cordis plugin  == one WASM module instance
//!   - "plugin A depends on plugin B's capability" == "wasm A calls wasm B's
//!     exported function through the host bridge"
//!   - registration mechanisms (provide / effect / on / emit) work and unwind

use std::sync::Arc;
use wac_core::fiber::FiberState;
use wac_core::{Context, PluginSpec};
use wac_host::channel::{ResourceTable, SharedRing};
use wac_host::engine::{build_engine, EngineOptions};
use wac_host::host::{InstanceRegistry, WasmPlugin, WasmService};
use wac_host::manifest::Manifest;

// Provider: registers its exported `do_search` function as service `web_search`.
// do_search(arg_handle) reads the query from a resource and returns a NEW
// resource handle — proving provider code actually executed.
const PROVIDER_WAT: &str = r#"
(module
  (import "wac" "provide"       (func $provide    (param i32 i32 i32 i32) (result i32)))
  (import "wac" "resource_read" (func $res_read   (param i32 i32) (result i32)))
  (import "wac" "resource_new"  (func $res_new    (param i32 i32) (result i32)))
  (import "wac" "effect"        (func $effect     (param i32 i32) (result i32)))
  (import "wac" "on"            (func $on         (param i32 i32 i32 i32) (result i32)))
  (import "wac" "log"           (func $log        (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0)   "web_search")
  (data (i32.const 16)  "do_search")
  (data (i32.const 32)  "torched")
  (data (i32.const 64)  "result:found-by-provider")
  (data (i32.const 128) "cleanup")
  (data (i32.const 160) "turn")
  (data (i32.const 192) "on_turn")

  (func (export "apply") (result i32)
    (call $provide (i32.const 0) (i32.const 10) (i32.const 16) (i32.const 9)) drop
    (call $effect (i32.const 128) (i32.const 7)) drop
    (call $on (i32.const 160) (i32.const 4) (i32.const 192) (i32.const 6)) drop
    (i32.const 0)
  )

  ;; THE service function — consumer calls this, in THIS plugin's store.
  (func (export "do_search") (param $arg i32) (result i32)
    (call $res_read (local.get $arg) (i32.const 32)) drop
    (call $res_new (i32.const 64) (i32.const 25))
  )

  (func (export "on_turn") (param $arg i32)
    (call $log (i32.const 64) (i32.const 25))
  )
  (func (export "cleanup") (call $log (i32.const 128) (i32.const 7)))
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

// Consumer: injects `web_search`; in apply() it does get() then call() into
// the provider's function, re-exports the result handle, and emits "turn".
const CONSUMER_WAT: &str = r#"
(module
  (import "wac" "get"          (func $get      (param i32 i32) (result i32)))
  (import "wac" "call"         (func $call     (param i32 i32) (result i32)))
  (import "wac" "provide"      (func $provide  (param i32 i32 i32 i32) (result i32)))
  (import "wac" "resource_new" (func $res_new  (param i32 i32) (result i32)))
  (import "wac" "emit"         (func $emit     (param i32 i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0)  "web_search")
  (data (i32.const 16) "rust-query")
  (data (i32.const 48) "probe_result")
  (data (i32.const 80) "turn")

  (func (export "apply") (result i32)
    (local $svc i32) (local $arg i32) (local $res i32)
    (local.set $svc (call $get (i32.const 0) (i32.const 10)))
    (if (i32.eqz (local.get $svc)) (then (return (i32.const 1))))
    (local.set $arg (call $res_new (i32.const 16) (i32.const 10)))
    ;; CALL THE OTHER WASM'S FUNCTION
    (local.set $res (call $call (local.get $svc) (local.get $arg)))
    (if (i32.eqz (local.get $res)) (then (return (i32.const 2))))
    (call $provide (i32.const 48) (i32.const 12) (i32.const 48) (i32.const 12)) drop
    (call $emit (i32.const 80) (i32.const 4) (local.get $res))
    (i32.const 0)
  )
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

fn new_engine() -> wasmtime::Engine {
    build_engine(&EngineOptions {
        pooling: false, // memory-constrained test env
        ..Default::default()
    })
    .unwrap()
}

#[allow(clippy::too_many_arguments)]
fn make_plugin(
    wat: &str,
    name: &str,
    inject: &[&str],
    engine: &wasmtime::Engine,
    resources: &Arc<ResourceTable>,
    ring: &Arc<SharedRing>,
    registry: &InstanceRegistry,
    trace: &Arc<std::sync::Mutex<Vec<String>>>,
) -> Arc<WasmPlugin> {
    Arc::new(
        WasmPlugin::new(
            engine,
            wat.as_bytes(),
            PluginSpec::new(name).inject(inject),
            Arc::clone(resources),
            Arc::clone(ring),
            Arc::clone(registry),
            Arc::clone(trace),
        )
        .unwrap(),
    )
}

#[test]
fn wasm_function_calls_another_wasm_function() {
    let engine = new_engine();
    let resources = Arc::new(ResourceTable::new());
    let ring = Arc::new(SharedRing::new(1024));
    let registry: InstanceRegistry = Arc::new(std::sync::Mutex::new(Default::default()));
    let trace: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let ctx = Context::new();

    // Consumer first with unmet dependency -> PENDING, apply must NOT run.
    let consumer = make_plugin(
        CONSUMER_WAT,
        "consumer",
        &["web_search"],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    );
    ctx.plugin(consumer).unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Pending));

    // Provider registers `web_search` -> its exported `do_search` function.
    let provider = make_plugin(
        PROVIDER_WAT,
        "provider",
        &[],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    );
    ctx.plugin(provider).unwrap();

    assert_eq!(ctx.fiber_state("provider"), Some(FiberState::Active));
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));

    // The registered service is a FUNCTION service, not a data blob.
    let svc_handle = *ctx.get::<u32>("web_search").expect("web_search service");
    let svc = resources
        .get::<WasmService>(svc_handle)
        .expect("function service in resource table");
    assert_eq!(svc.name, "web_search");
    assert_eq!(svc.provider, "provider");
    assert_eq!(svc.export_fn, "do_search");

    // Consumer called provider's do_search in apply(), then re-exported the
    // result handle. Its existence proves the cross-wasm call completed.
    let probe = *ctx
        .get::<u32>("probe_result")
        .expect("probe result exported");
    let probe_svc = resources.get::<WasmService>(probe).unwrap();
    assert_eq!(probe_svc.provider, "consumer");

    // Both instances stayed alive during ACTIVE phase (needed for calls).
    assert!(registry.lock().unwrap().contains_key("provider"));
    assert!(registry.lock().unwrap().contains_key("consumer"));
}

#[test]
fn removing_provider_function_unloads_consumer() {
    let engine = new_engine();
    let resources = Arc::new(ResourceTable::new());
    let ring = Arc::new(SharedRing::new(1024));
    let registry: InstanceRegistry = Arc::new(std::sync::Mutex::new(Default::default()));
    let trace: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let ctx = Context::new();

    ctx.plugin(make_plugin(
        PROVIDER_WAT,
        "provider",
        &[],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    ))
    .unwrap();
    ctx.plugin(make_plugin(
        CONSUMER_WAT,
        "consumer",
        &["web_search"],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    ))
    .unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));

    ctx.unplugin("provider").unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Disposed));
    assert!(ctx.get::<u32>("web_search").is_none());
    // provider instance removed; effect cleanup disposer still ran via its Arc
    assert!(!registry.lock().unwrap().contains_key("provider"));
}

#[test]
fn manifest_parses_dsh_style_plugin_tree() {
    let yaml = r#"
insert:
  - id: web-provider
    name: 'wasm:web-search'
    wasm: examples/provider.wat
group:
  - id: shell
    isolate: [executor]
    plugins:
      - id: bash
        name: 'wasm:bash'
        wasm: examples/consumer.wat
        inject: [executor]
"#;
    let m = Manifest::from_yaml_str(yaml).unwrap();
    let flat = m.flatten();
    assert_eq!(flat.len(), 2);
    assert_eq!(flat[1].isolate, "shell");
    assert_eq!(flat[1].inject, vec!["executor"]);
}

// ---------------------------------------------------------------------------
// Registration mechanisms: verify effect / on / emit are real, observable,
// and unwound on unload — not just no-ops.
// ---------------------------------------------------------------------------
const REACTIVE_PROVIDER_WAT: &str = r#"
(module
  (import "wac" "provide"       (func $provide     (param i32 i32 i32 i32) (result i32)))
  (import "wac" "resource_new"  (func $res_new     (param i32 i32) (result i32)))
  (import "wac" "effect"        (func $effect      (param i32 i32) (result i32)))
  (import "wac" "on"            (func $on          (param i32 i32 i32 i32) (result i32)))
  (import "wac" "log"           (func $log         (param i32 i32)))
  (memory (export "memory") 1)
  (data (i32.const 112) "HANDLER_RAN")
  (data (i32.const 0)   "marker")      ;; 0..6
  (data (i32.const 16)  "turn")        ;; 16..20
  (data (i32.const 32)  "handler")     ;; 32..38
  (data (i32.const 48)  "handler_fired") ;; 48..61
  (data (i32.const 80)  "cleanup")     ;; 80..87
  (data (i32.const 96)  "cleaned")     ;; 96..103

  (func (export "apply") (result i32)
    ;; effect("cleanup")
    (call $effect (i32.const 80) (i32.const 7)) drop
    ;; on("turn", "handler")
    (call $on (i32.const 16) (i32.const 4) (i32.const 32) (i32.const 7)) drop
    (i32.const 0)
  )
  ;; handler: called by emit("turn"). Provides marker service as proof.
  (func (export "handler") (param $arg i32)
    (call $log (i32.const 112) (i32.const 11))
    (call $provide (i32.const 48) (i32.const 13) (i32.const 48) (i32.const 13)) drop
  )
  ;; cleanup: called on effect unwind (unload). Logs to shared trace as proof.
  (data (i32.const 144) "CLEANED")
  (func (export "cleanup")
    (call $log (i32.const 144) (i32.const 7))
  )
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

const EMITTER_WAT: &str = r#"
(module
  (import "wac" "emit"         (func $emit     (param i32 i32 i32)))
  (import "wac" "resource_new" (func $res_new  (param i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "turn")   ;; 0..4
  (data (i32.const 16) "x")     ;; 16..17
  (func (export "apply") (result i32)
    (local $arg i32)
    (local.set $arg (call $res_new (i32.const 16) (i32.const 1)))
    (call $emit (i32.const 0) (i32.const 4) (local.get $arg))
    (i32.const 0)
  )
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

#[test]
fn effect_and_event_registration_fire_and_unwind() {
    let engine = new_engine();
    let resources = Arc::new(ResourceTable::new());
    let ring = Arc::new(SharedRing::new(1024));
    let registry: InstanceRegistry = Arc::new(std::sync::Mutex::new(Default::default()));
    let trace: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let ctx = Context::new();

    // Reactive provider registers effect(cleanup) + on("turn", handler).
    ctx.plugin(make_plugin(
        REACTIVE_PROVIDER_WAT,
        "reactive",
        &[],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    ))
    .unwrap();

    // Handler must be registered on the shared EventBus.
    assert_eq!(
        ctx.handler_count("turn"),
        1,
        "on() should register a handler"
    );

    // Emitter emits "turn" during apply -> should invoke provider's handler.
    ctx.plugin(make_plugin(
        EMITTER_WAT,
        "emitter",
        &[],
        &engine,
        &resources,
        &ring,
        &registry,
        &trace,
    ))
    .unwrap();
    assert_eq!(ctx.fiber_state("emitter"), Some(FiberState::Active));

    // on/emit really fired: provider's handler provided "handler_fired".
    assert!(
        ctx.get::<u32>("handler_fired").is_some(),
        "emit should have invoked the provider's registered event handler"
    );

    // Unload provider: effect cleanup should run and log "CLEANED" to the
    // shared trace (survives instance teardown).
    ctx.unplugin("reactive").unwrap();
    assert!(
        trace.lock().unwrap().iter().any(|s| s == "CLEANED"),
        "effect cleanup should have executed on unwind; trace={:?}",
        trace.lock().unwrap()
    );
}
