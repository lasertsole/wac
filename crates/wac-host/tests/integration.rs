//! End-to-end: real WASM modules loaded as Cordis plugins, wired by wac-core.
//!
//! WAT source is compiled in-process by wasmtime. The two plugins exercise:
//! - host function injection (wac.log, wac.provide, wac.get, wac.resource_new)
//! - dependency-gated activation (consumer injects [tools] from provider)
//! - zero-copy resource handles (u32 handle crosses, payload stays in host)

use std::sync::Arc;
use wac_core::{Context, FiberState, PluginSpec};
use wac_host::channel::{ResourceTable, SharedRing};
use wac_host::engine::{build_engine, EngineOptions};
use wac_host::host::{WasmPlugin, WasmService};
use wac_host::manifest::Manifest;

/// Provider plugin: on `apply`, writes a payload into host memory via
/// `resource_new`, then registers it as the `tools` service via `wac.provide`.
const PROVIDER_WAT: &str = r#"
(module
  (import "wac" "resource_new" (func $res_new (param i32 i32) (result i32)))
  (import "wac" "provide" (func $provide (param i32 i32 i32) (result i32)))
  (import "wac" "log" (func $log (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0) "web_search")   ;; ptr=0 len=10
  (data (i32.const 16) "provider-online") ;; ptr=16 len=15

  (func (export "apply") (result i32)
    (local $handle i32)
    ;; handle = resource_new(payload_ptr=16, len=15)
    (local.set $handle (call $res_new (i32.const 16) (i32.const 15)))
    ;; log a startup line (ptr=16,len=15)
    (call $log (i32.const 16) (i32.const 15))
    ;; provide("web_search", handle)
    (call $provide (i32.const 0) (i32.const 10) (local.get $handle))
    drop
    (i32.const 0)
  )
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

/// Consumer plugin: injects `tools`. On `apply`, calls `wac.get("web_search")`
/// and verifies a non-zero handle came back (dependency was satisfied).
const CONSUMER_WAT: &str = r#"
(module
  (import "wac" "get" (func $get (param i32 i32) (result i32)))
  (import "wac" "log" (func $log (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0) "web_search")
  (data (i32.const 32) "consumer-ok")

  (func (export "apply") (result i32)
    (local $h i32)
    (local.set $h (call $get (i32.const 0) (i32.const 10)))
    (if (result i32) (i32.eqz (local.get $h))
      (then (i32.const 1))          ;; no service -> failure
      (else
        (call $log (i32.const 32) (i32.const 11))
        (i32.const 0)))
  )
  (func (export "dispose") (result i32) (i32.const 0))
)
"#;

fn make_plugin(
    wat: &str,
    name: &str,
    inject: &[&str],
    engine: &wasmtime::Engine,
    res: &Arc<ResourceTable>,
    ring: &Arc<SharedRing>,
) -> Arc<WasmPlugin> {
    Arc::new(
        WasmPlugin::new(
            engine,
            wat.as_bytes(),
            PluginSpec::new(name).inject(inject),
            Arc::clone(res),
            Arc::clone(ring),
        )
        .unwrap(),
    )
}

#[test]
fn wasm_plugins_are_orchestrated_by_cordis_semantics() {
    let engine = build_engine(&EngineOptions {
        pooling: false, // memory-constrained test env; production uses pooling
        ..Default::default()
    })
    .unwrap();
    let resources = Arc::new(ResourceTable::new());
    let ring = Arc::new(SharedRing::new(1024));
    let ctx = Context::new();

    // Register consumer FIRST with an unmet dependency — must stay PENDING.
    let consumer = make_plugin(
        CONSUMER_WAT,
        "consumer",
        &["web_search"],
        &engine,
        &resources,
        &ring,
    );
    ctx.plugin(consumer).unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Pending));

    // Register provider — provides `web_search` via host function during apply.
    let provider = make_plugin(PROVIDER_WAT, "provider", &[], &engine, &resources, &ring);
    ctx.plugin(provider).unwrap();

    assert_eq!(ctx.fiber_state("provider"), Some(FiberState::Active));
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));

    // The service is a WasmService holding only an integer handle.
    let svc = ctx
        .get::<WasmService>("web_search")
        .expect("service registered");
    assert_eq!(svc.name, "web_search");
    assert_eq!(std::mem::size_of_val(&svc.handle), 4);

    // Payload lives in the host resource table, retrievable by handle only.
    assert_eq!(
        resources.with::<String, _>(svc.handle, |s| s.clone()),
        Some("provider-online".to_string())
    );
}

#[test]
fn unregistering_provider_unloads_wasm_consumer() {
    let engine = build_engine(&EngineOptions {
        pooling: false, // memory-constrained test env; production uses pooling
        ..Default::default()
    })
    .unwrap();
    let resources = Arc::new(ResourceTable::new());
    let ring = Arc::new(SharedRing::new(1024));
    let ctx = Context::new();

    ctx.plugin(make_plugin(
        PROVIDER_WAT,
        "provider",
        &[],
        &engine,
        &resources,
        &ring,
    ))
    .unwrap();
    ctx.plugin(make_plugin(
        CONSUMER_WAT,
        "consumer",
        &["web_search"],
        &engine,
        &resources,
        &ring,
    ))
    .unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));

    ctx.unplugin("provider").unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Disposed));
    assert!(ctx.get::<WasmService>("web_search").is_none());
}

#[test]
fn manifest_parses_real_dsh_style_plugin_tree() {
    let yaml = r#"
insert:
  - id: web-provider
    name: 'wasm:web-search'
    wasm: examples/provider.wasm
    config:
      timeoutMs: 30000
group:
  - id: shell
    isolate: [executor]
    plugins:
      - id: bash
        name: 'wasm:bash'
        wasm: examples/bash.wasm
        inject: [executor]
"#;
    let m = Manifest::from_yaml_str(yaml).unwrap();
    let flat = m.flatten();
    assert_eq!(flat.len(), 2); // provider + group's bash
    assert_eq!(flat[0].inject.len(), 0);
    assert_eq!(flat[1].isolate, "shell");
    assert_eq!(flat[1].inject, vec!["executor"]);
}
