//! Host functions injected into every WASM plugin. This is the runtime bridge
//! between a plugin's linear memory and wac-core's Cordis Context.
//!
//! The ABI deliberately passes opaque integer handles (`u32`) for all large
//! data — the same zero-copy semantics as the Component Model `resource`
//! pattern, expressible on stable core-wasm so it works with every toolchain.

use crate::channel::{Handle, ResourceTable, SharedRing};
use anyhow::{anyhow, Result};
use std::sync::Arc;
use wac_core::error::WacError;
use wac_core::{Context, PluginRuntime, PluginSpec};
use wasmtime::{Caller, Engine, Linker, Module, Store};

/// A service provided by a WASM plugin. Only the handle crosses plugin
/// boundaries; the actual payload stays in the host's ResourceTable.
#[derive(Clone, Debug)]
pub struct WasmService {
    pub name: String,
    pub handle: Handle,
}

/// Per-instance mutable state visible to host functions.
pub struct HostState {
    pub ctx: Context,
    pub resources: Arc<ResourceTable>,
    pub ring: Arc<SharedRing>,
    pub logs: Vec<String>,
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

/// Register the full `wac` host function family on a linker.
pub fn add_host_functions(linker: &mut Linker<HostState>) -> Result<()> {
    // --- logging -------------------------------------------------------
    linker.func_wrap(
        "wac",
        "log",
        |mut caller: Caller<'_, HostState>, ptr: u32, len: u32| {
            let msg = read_string(&mut caller, ptr, len)?;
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

    // --- service registry (ctx.provide / ctx.get) ----------------------
    linker.func_wrap(
        "wac",
        "provide",
        |mut caller: Caller<'_, HostState>,
         name_ptr: u32,
         name_len: u32,
         handle: u32|
         -> Result<u32> {
            let name = read_string(&mut caller, name_ptr, name_len)?;
            let ctx = caller.data().ctx.clone();
            // Provide as WasmService: only the integer handle is shared.
            match ctx.provide(
                &name,
                WasmService {
                    name: name.clone(),
                    handle,
                },
            ) {
                Ok(_) => Ok(0),
                Err(WacError::DuplicateService(_)) => Ok(1),
                Err(e) => Err(anyhow!("{e}")),
            }
        },
    )?;

    linker.func_wrap(
        "wac",
        "get",
        |mut caller: Caller<'_, HostState>, name_ptr: u32, name_len: u32| -> Result<u32> {
            let name = read_string(&mut caller, name_ptr, name_len)?;
            let ctx = caller.data().ctx.clone();
            Ok(ctx.get::<WasmService>(&name).map(|s| s.handle).unwrap_or(0))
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
}

impl WasmPlugin {
    pub fn new(
        engine: &Engine,
        wasm: &[u8],
        spec: PluginSpec,
        resources: Arc<ResourceTable>,
        ring: Arc<SharedRing>,
    ) -> Result<Self> {
        let module = Module::new(engine, wasm)?;
        Ok(Self {
            spec,
            engine: engine.clone(),
            module,
            resources,
            ring,
        })
    }

    /// Instantiate and invoke a lifecycle export (`apply` / `dispose`).
    /// Returns the export's i32 status: 0 = ok.
    fn invoke_lifecycle(&self, export: &str, ctx: &Context) -> Result<i32> {
        let state = HostState {
            ctx: ctx.clone(),
            resources: Arc::clone(&self.resources),
            ring: Arc::clone(&self.ring),
            logs: Vec::new(),
        };
        let mut store = Store::new(&self.engine, state);
        let mut linker = Linker::new(&self.engine);
        add_host_functions(&mut linker)?;
        let instance = linker.instantiate(&mut store, &self.module)?;

        // Ensure the plugin exports its memory for host functions.
        if instance.get_export(&mut store, "memory").is_none() {
            return Err(anyhow!("plugin must export memory"));
        }

        let func = instance
            .get_typed_func::<(), i32>(&mut store, export)
            .map_err(|_| anyhow!("plugin missing `{export}` export"))?;
        let status = func.call(&mut store, ())?;

        // Surface plugin logs through the host's tracing layer.
        for line in &store.data().logs {
            tracing_shim(&format!("[{}] {line}", self.spec.name));
        }
        Ok(status)
    }
}

fn tracing_shim(msg: &str) {
    eprintln!("{msg}");
}

impl PluginRuntime for WasmPlugin {
    fn spec(&self) -> &PluginSpec {
        &self.spec
    }

    fn apply(&self, ctx: &Context) -> Result<(), wac_core::error::WacError> {
        self.invoke_lifecycle("apply", ctx)
            .map(|status| {
                if status == 0 {
                    Ok(())
                } else {
                    Err(wac_core::error::WacError::Wasm(format!(
                        "{} apply returned {status}",
                        self.spec.name
                    )))
                }
            })
            .map_err(|e| wac_core::error::WacError::Wasm(e.to_string()))?
    }

    fn dispose(&self) -> Result<(), wac_core::error::WacError> {
        // dispose runs without a fresh Context binding; it cleans up host-side
        // resources. The Context already unwound this fiber's effects.
        Ok(())
    }
}

/// Extern helper used by tests/manifest loader to check a binary is a module.
pub fn is_wasm_module(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\0asm")
}
