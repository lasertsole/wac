//! Host functions injected into every WASM plugin — the runtime bridge between
//! a plugin's linear memory and wac-core's Cordis Context.
//!
//! Mapping (aligned with DeepSeek Harness cordis):
//!   one cordis plugin                -> one WASM module instance
//!   ctx.provide('tools', impl)       -> wac.provide(name, export_fn)
//!   ctx.tools.<method>(...)          -> wac.call(service_handle, arg_handle)
//!   ctx.effect(cleanup)              -> wac.effect(cleanup_export_fn)
//!   ctx.on(event, handler)           -> wac.on(event, handler_export_fn)
//!   ctx.emit(event, payload)         -> wac.emit(event, arg_handle)
//!
//! Cross-plugin calls are bridged by the host because wasmtime instances live
//! in separate Stores. Only integer handles cross the boundary (zero copy).

use crate::channel::{ResourceTable, SharedRing};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use wac_core::error::WacError;
use wac_core::event::{downcast, handler, payload, Outcome};
use wac_core::{Context, Disposer, PluginRuntime, PluginSpec};
use wasmtime::{Caller, Engine, Instance, Linker, Module, Store};

/// A **function service**: the provider plugin exports a WASM function; the
/// host registers it under a service name. This mirrors cordis where a Service
/// is a callable capability (`ctx.tools.register`), not a passive data blob.
#[derive(Clone, Debug)]
pub struct WasmService {
    pub name: String,
    /// Provider plugin name (key into the instance registry).
    pub provider: String,
    /// Name of the provider's exported function implementing the service.
    pub export_fn: String,
}

/// An event handler that points at a WASM exported function in a plugin.
#[derive(Clone, Debug)]
pub struct WasmEventHandler {
    pub plugin: String,
    pub export_fn: String,
}

/// A live plugin instance. Kept alive for the whole ACTIVE phase so that other
/// plugins can call its exported service functions.
pub struct PluginInstance {
    pub store: Store<HostState>,
    pub instance: Instance,
    pub name: String,
}

pub type InstanceMap = HashMap<String, Arc<Mutex<PluginInstance>>>;
pub type InstanceRegistry = Arc<Mutex<InstanceMap>>;

/// Per-instance mutable state visible to host functions. `instances` is Weak
/// to avoid an Arc cycle (registry -> instance -> store -> HostState -> registry).
pub struct HostState {
    pub ctx: Context,
    pub resources: Arc<ResourceTable>,
    pub ring: Arc<SharedRing>,
    pub instances: Weak<Mutex<InstanceMap>>,
    pub plugin_name: String,
    pub logs: Vec<String>,
    /// Disposers returned by provide() outside apply() (e.g. inside effect
    /// cleanup or event handlers) must be retained or RAII drops unregister
    /// the service immediately.
    pub retained: Vec<Disposer>,
    /// Shared observability log, survives plugin teardown.
    pub trace: Arc<Mutex<Vec<String>>>,
}

fn read_string(caller: &mut Caller<'_, HostState>, ptr: u32, len: u32) -> Result<String> {
    let memory = caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| anyhow!("plugin has no exported memory"))?;
    let data = memory.data(caller);
    let start = ptr as usize;
    let end = start
        .checked_add(len as usize)
        .ok_or_else(|| anyhow!("string bounds overflow"))?;
    let bytes = data
        .get(start..end)
        .ok_or_else(|| anyhow!("string out of bounds"))?;
    String::from_utf8(bytes.to_vec()).map_err(Into::into)
}

fn write_bytes(caller: &mut Caller<'_, HostState>, ptr: u32, bytes: &[u8]) -> Result<()> {
    let memory = caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| anyhow!("plugin has no exported memory"))?;
    memory.write(caller, ptr as usize, bytes)?;
    Ok(())
}

fn current_instance(state: &HostState) -> Result<Arc<Mutex<PluginInstance>>> {
    let registry = state
        .instances
        .upgrade()
        .ok_or_else(|| anyhow!("instance registry gone"))?;
    let found = registry.lock().unwrap().get(&state.plugin_name).cloned();
    found.ok_or_else(|| anyhow!("current plugin instance not registered"))
}

/// Register the full `wac` host function family on a linker.
pub fn add_host_functions(linker: &mut Linker<HostState>) -> Result<()> {
    // --- logging -------------------------------------------------------
    linker.func_wrap(
        "wac",
        "log",
        |mut caller: Caller<'_, HostState>, ptr: u32, len: u32| {
            let msg = read_string(&mut caller, ptr, len)?;
            caller.data().trace.lock().unwrap().push(msg.clone());
            caller.data_mut().logs.push(msg);
            Ok(())
        },
    )?;

    // --- zero-copy resource handles ------------------------------------
    linker.func_wrap(
        "wac",
        "resource_new",
        |mut caller: Caller<'_, HostState>, ptr: u32, len: u32| -> Result<u32> {
            let payload = read_string(&mut caller, ptr, len)?;
            Ok(caller.data().resources.insert(payload))
        },
    )?;
    linker.func_wrap(
        "wac",
        "resource_len",
        |caller: Caller<'_, HostState>, handle: u32| -> Result<u32> {
            caller
                .data()
                .resources
                .with::<String, _>(handle, |s| s.len() as u32)
                .ok_or_else(|| anyhow!("invalid handle {handle}"))
        },
    )?;
    linker.func_wrap(
        "wac",
        "resource_read",
        |caller: Caller<'_, HostState>, handle: u32, out_ptr: u32| -> Result<u32> {
            let bytes = caller
                .data()
                .resources
                .with::<String, _>(handle, |s| s.as_bytes().to_vec())
                .ok_or_else(|| anyhow!("invalid handle {handle}"))?;
            let mut caller = caller;
            write_bytes(&mut caller, out_ptr, &bytes)?;
            Ok(bytes.len() as u32)
        },
    )?;
    linker.func_wrap(
        "wac",
        "resource_drop",
        |caller: Caller<'_, HostState>, handle: u32| -> Result<u32> {
            Ok(caller.data().resources.drop_handle(handle) as u32)
        },
    )?;

    // --- shared-memory ring (true zero copy) ---------------------------
    linker.func_wrap(
        "wac",
        "ring_write",
        |mut caller: Caller<'_, HostState>, ptr: u32, len: u32| -> Result<u32> {
            let bytes = {
                let memory = caller
                    .get_export("memory")
                    .and_then(|e| e.into_memory())
                    .ok_or_else(|| anyhow!("no memory"))?;
                let data = memory.data(&caller);
                let start = ptr as usize;
                let end = start
                    .checked_add(len as usize)
                    .ok_or_else(|| anyhow!("overflow"))?;
                data.get(start..end).ok_or_else(|| anyhow!("oob"))?.to_vec()
            };
            Ok(caller.data().ring.write(&bytes) as u32)
        },
    )?;
    linker.func_wrap(
        "wac",
        "ring_read",
        |mut caller: Caller<'_, HostState>, out_ptr: u32, max: u32| -> Result<u32> {
            let bytes = caller.data().ring.read(max as usize);
            write_bytes(&mut caller, out_ptr, &bytes)?;
            Ok(bytes.len() as u32)
        },
    )?;

    // --- service registration: provide(name, export_fn) -----------------
    // The provider registers one of its exported functions as a callable
    // service. This is the cordis Service seam: Definition + Provider.
    linker.func_wrap(
        "wac",
        "provide",
        |mut caller: Caller<'_, HostState>,
         name_ptr: u32,
         name_len: u32,
         fn_ptr: u32,
         fn_len: u32|
         -> Result<u32> {
            let name = read_string(&mut caller, name_ptr, name_len)?;
            let export_fn = read_string(&mut caller, fn_ptr, fn_len)?;
            let plugin = caller.data().plugin_name.clone();
            let ctx = caller.data().ctx.clone();
            let svc = WasmService {
                name: name.clone(),
                provider: plugin.clone(),
                export_fn,
            };
            // Store the function service in the shared resource table; the
            // handle is what consumers receive. Only 4 bytes cross the boundary.
            let handle = caller.data().resources.insert(svc);
            match ctx.provide(&name, handle) {
                Ok(disposer) => {
                    caller.data_mut().retained.push(disposer);
                    Ok(handle)
                }
                Err(WacError::DuplicateService(_)) => Ok(0),
                Err(e) => Err(anyhow!("{e}")),
            }
        },
    )?;

    // --- service lookup: get(name) -> service handle --------------------
    linker.func_wrap(
        "wac",
        "get",
        |mut caller: Caller<'_, HostState>, name_ptr: u32, name_len: u32| -> Result<u32> {
            let name = read_string(&mut caller, name_ptr, name_len)?;
            let ctx = caller.data().ctx.clone();
            Ok(ctx.get::<u32>(&name).map(|v| *v).unwrap_or(0))
        },
    )?;

    // --- cross-plugin function call: call(svc_handle, arg_handle) -------
    // THIS is the "wasm function depends on another wasm function" bridge.
    // Consumer passes a service handle and an argument handle; the host
    // dispatches into the provider's exported function in the provider's Store.
    linker.func_wrap(
        "wac",
        "call",
        |caller: Caller<'_, HostState>, svc_handle: u32, arg_handle: u32| -> Result<u32> {
            let svc = caller
                .data()
                .resources
                .get::<WasmService>(svc_handle)
                .ok_or_else(|| anyhow!("invalid service handle {svc_handle}"))?;
            let registry = caller
                .data()
                .instances
                .upgrade()
                .ok_or_else(|| anyhow!("instance registry gone"))?;
            let provider = registry
                .lock()
                .unwrap()
                .get(&svc.provider)
                .cloned()
                .ok_or_else(|| anyhow!("provider `{}` is not active", svc.provider))?;
            let result = {
                let mut inst = provider
                    .lock()
                    .map_err(|_| anyhow!("provider instance poisoned"))?;
                let PluginInstance {
                    store, instance, ..
                } = &mut *inst;
                let func = instance
                    .get_typed_func::<u32, u32>(&mut *store, &svc.export_fn)
                    .map_err(|e| anyhow!("service `{}` export missing: {e}", svc.export_fn))?;
                func.call(&mut *store, arg_handle)?
            };
            Ok(result)
        },
    )?;

    // --- reversible effect registration: effect(cleanup_export_fn) ------
    linker.func_wrap(
        "wac",
        "effect",
        |mut caller: Caller<'_, HostState>, fn_ptr: u32, fn_len: u32| -> Result<u32> {
            let export_fn = read_string(&mut caller, fn_ptr, fn_len)?;
            let inst = current_instance(caller.data())?;
            let ctx = caller.data().ctx.clone();
            ctx.effect(move || {
                let inst = Arc::clone(&inst);
                let export_fn = export_fn.clone();
                Disposer::new(move || {
                    let Ok(mut guard) = inst.lock() else {
                        return;
                    };
                    {
                        let PluginInstance {
                            store, instance, ..
                        } = &mut *guard;
                        if let Ok(func) = instance.get_typed_func::<(), ()>(&mut *store, &export_fn)
                        {
                            let _ = func.call(&mut *store, ());
                        }
                    }
                })
            });
            Ok(0)
        },
    )?;

    // --- event subscription: on(event, handler_export_fn) ---------------
    linker.func_wrap(
        "wac",
        "on",
        |mut caller: Caller<'_, HostState>,
         ev_ptr: u32,
         ev_len: u32,
         fn_ptr: u32,
         fn_len: u32|
         -> Result<u32> {
            let event = read_string(&mut caller, ev_ptr, ev_len)?;
            let export_fn = read_string(&mut caller, fn_ptr, fn_len)?;
            let plugin = caller.data().plugin_name.clone();
            let registry = caller
                .data()
                .instances
                .upgrade()
                .ok_or_else(|| anyhow!("instance registry gone"))?;
            // Only clone the Arc here; do NOT lock the instance — apply() is
            // holding its lock while this host function runs.
            let inst = registry
                .lock()
                .unwrap()
                .get(&plugin)
                .cloned()
                .ok_or_else(|| anyhow!("current plugin instance not registered"))?;
            let ctx = caller.data().ctx.clone();
            let h = WasmEventHandler {
                plugin: plugin.clone(),
                export_fn,
            };
            let cb = handler(move |p: wac_core::Payload| {
                let arg = downcast::<u32>(&p).copied().unwrap_or(0);
                let mut guard = match inst.lock() {
                    Ok(g) => g,
                    Err(_) => return Outcome::Pass(p),
                };
                let PluginInstance {
                    store, instance, ..
                } = &mut *guard;
                if let Ok(func) = instance.get_typed_func::<u32, ()>(&mut *store, &h.export_fn) {
                    let _ = func.call(&mut *store, arg);
                }
                Outcome::Pass(p)
            });
            ctx.on(&event, cb);
            Ok(0)
        },
    )?;

    // --- event emission: emit(event, arg_handle) ------------------------
    linker.func_wrap(
        "wac",
        "emit",
        |mut caller: Caller<'_, HostState>,
         ev_ptr: u32,
         ev_len: u32,
         arg_handle: u32|
         -> Result<()> {
            let event = read_string(&mut caller, ev_ptr, ev_len)?;
            let ctx = caller.data().ctx.clone();
            ctx.emit(&event, payload(arg_handle));
            Ok(())
        },
    )?;

    Ok(())
}

/// A WASM binary loaded as a Cordis plugin. Implements the same trait as
/// native plugins, so the Context treats both uniformly.
pub struct WasmPlugin {
    spec: PluginSpec,
    engine: Engine,
    module: Module,
    resources: Arc<ResourceTable>,
    ring: Arc<SharedRing>,
    registry: InstanceRegistry,
    trace: Arc<Mutex<Vec<String>>>,
}

impl WasmPlugin {
    pub fn new(
        engine: &Engine,
        wasm: &[u8],
        spec: PluginSpec,
        resources: Arc<ResourceTable>,
        ring: Arc<SharedRing>,
        registry: InstanceRegistry,
        trace: Arc<Mutex<Vec<String>>>,
    ) -> Result<Self> {
        let module = Module::new(engine, wasm)?;
        Ok(Self {
            spec,
            engine: engine.clone(),
            module,
            resources,
            ring,
            registry,
            trace,
        })
    }

    /// Create a fresh Store+Instance, register it as the live instance, then
    /// invoke a lifecycle export. The instance stays in the registry so other
    /// plugins can call its service functions during the ACTIVE phase.
    fn instantiate_and_call(&self, export: &str, ctx: &Context) -> Result<i32> {
        let state = HostState {
            ctx: ctx.clone(),
            resources: Arc::clone(&self.resources),
            ring: Arc::clone(&self.ring),
            instances: Arc::downgrade(&self.registry),
            plugin_name: self.spec.name.clone(),
            logs: Vec::new(),
            retained: Vec::new(),
            trace: Arc::clone(&self.trace),
        };
        let mut store = Store::new(&self.engine, state);
        let mut linker = Linker::new(&self.engine);
        add_host_functions(&mut linker)?;
        let instance = linker.instantiate(&mut store, &self.module)?;
        if instance.get_export(&mut store, "memory").is_none() {
            return Err(anyhow!("plugin must export memory"));
        }

        let live = Arc::new(Mutex::new(PluginInstance {
            store,
            instance,
            name: self.spec.name.clone(),
        }));
        self.registry
            .lock()
            .unwrap()
            .insert(self.spec.name.clone(), Arc::clone(&live));

        let status = {
            let mut guard = live
                .lock()
                .map_err(|_| anyhow!("plugin instance poisoned"))?;
            let PluginInstance {
                store, instance, ..
            } = &mut *guard;
            let func = instance
                .get_typed_func::<(), i32>(&mut *store, export)
                .map_err(|_| anyhow!("plugin missing `{export}` export"))?;
            func.call(&mut *store, ())?
        };

        let logs = {
            let guard = live.lock().unwrap();
            guard.store.data().logs.clone()
        };
        for line in logs {
            tracing_shim(&format!("[{}] {line}", self.spec.name));
        }
        Ok(status)
    }

    /// Directly invoke the plugin's `dispose` export and remove its instance.
    /// Effect disposers hold their own Arc<Mutex<PluginInstance>>, so they can
    /// still call cleanup functions after this removal.
    fn call_dispose(&self) -> Result<()> {
        let live = self.registry.lock().unwrap().remove(&self.spec.name);
        if let Some(live) = live {
            let mut guard = live
                .lock()
                .map_err(|_| anyhow!("plugin instance poisoned"))?;
            let PluginInstance {
                store, instance, ..
            } = &mut *guard;
            if let Ok(func) = instance.get_typed_func::<(), i32>(&mut *store, "dispose") {
                let _ = func.call(&mut *store, ());
            }
        }
        Ok(())
    }
}

fn tracing_shim(msg: &str) {
    eprintln!("{msg}");
}

impl PluginRuntime for WasmPlugin {
    fn spec(&self) -> &PluginSpec {
        &self.spec
    }

    fn apply(&self, ctx: &Context) -> Result<(), WacError> {
        let status = self
            .instantiate_and_call("apply", ctx)
            .map_err(|e| WacError::Wasm(e.to_string()))?;
        if status == 0 {
            Ok(())
        } else {
            Err(WacError::Wasm(format!(
                "{} apply returned {status}",
                self.spec.name
            )))
        }
    }

    fn dispose(&self) -> Result<(), WacError> {
        self.call_dispose()
            .map_err(|e| WacError::Wasm(e.to_string()))
    }
}

/// Check whether bytes look like a WASM module.
pub fn is_wasm_module(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\0asm")
}
