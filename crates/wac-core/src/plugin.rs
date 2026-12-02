//! Plugin abstraction. Both native Rust closures and WASM components implement
//! this trait, so the Context treats them uniformly.

use crate::context::Context;
use crate::error::Result;

#[derive(Clone, Debug)]
pub struct PluginSpec {
    pub name: String,
    pub inject: Vec<String>,
    /// Empty string means the global isolate. Mirrors dsh's `isolate:` blocks.
    pub isolate: String,
}

impl PluginSpec {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            inject: Vec::new(),
            isolate: String::new(),
        }
    }

    pub fn inject(mut self, names: &[&str]) -> Self {
        self.inject = names.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn isolate(mut self, id: impl Into<String>) -> Self {
        self.isolate = id.into();
        self
    }
}

pub trait PluginRuntime: Send + Sync + 'static {
    fn spec(&self) -> &PluginSpec;

    /// Called once the Fiber enters ACTIVE and all injected services are ready.
    fn apply(&self, ctx: &Context) -> Result<()>;

    /// Called when the Fiber leaves ACTIVE, before effects are unwound.
    fn dispose(&self) -> Result<()> {
        Ok(())
    }
}

type ApplyFn = Box<dyn Fn(&Context) -> Result<()> + Send + Sync>;
type DisposeFn = Option<Box<dyn Fn() -> Result<()> + Send + Sync>>;

/// A native plugin backed by a Rust closure — used for host-provided services
/// and for tests. WASM plugins live in `wac-host`.
pub struct NativePlugin {
    spec: PluginSpec,
    apply_fn: ApplyFn,
    dispose_fn: DisposeFn,
}

impl NativePlugin {
    pub fn new<F>(spec: PluginSpec, apply_fn: F) -> Self
    where
        F: Fn(&Context) -> Result<()> + Send + Sync + 'static,
    {
        Self {
            spec,
            apply_fn: Box::new(apply_fn),
            dispose_fn: None,
        }
    }

    pub fn with_dispose<F>(mut self, dispose_fn: F) -> Self
    where
        F: Fn() -> Result<()> + Send + Sync + 'static,
    {
        self.dispose_fn = Some(Box::new(dispose_fn));
        self
    }
}

impl PluginRuntime for NativePlugin {
    fn spec(&self) -> &PluginSpec {
        &self.spec
    }

    fn apply(&self, ctx: &Context) -> Result<()> {
        (self.apply_fn)(ctx)
    }

    fn dispose(&self) -> Result<()> {
        match &self.dispose_fn {
            Some(f) => f(),
            None => Ok(()),
        }
    }
}
