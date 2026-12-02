//! Context — the aggregate facade every plugin receives, equivalent to
//! cordis' `ctx`. It owns the service registry, event bus, plugin tree and
//! the Fiber state machine that drives dependency-aware activation.

use crate::effect::{Disposer, EffectScope};
use crate::error::{Result, WacError};
use crate::event::{EventBus, Handler, Outcome, Payload};
use crate::fiber::{Fiber, FiberState};
use crate::plugin::{PluginRuntime, PluginSpec};
use crate::service::{ServiceKey, ServiceRegistry, ServiceValue};
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

pub struct Context {
    inner: Arc<ContextInner>,
}

impl Clone for Context {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

struct ContextInner {
    services: Arc<ServiceRegistry>,
    events: Arc<EventBus>,
    specs: RwLock<HashMap<String, PluginSpec>>,
    runtimes: RwLock<HashMap<String, Arc<dyn PluginRuntime>>>,
    fibers: RwLock<HashMap<String, Fiber>>,
    scopes: RwLock<HashMap<String, Arc<EffectScope>>>,
    /// Scope of the plugin currently inside `apply()`. Registrations made
    /// during apply are bound to that plugin and unwound when it unloads.
    current_scope: RwLock<Option<Arc<EffectScope>>>,
    current_isolate: RwLock<Option<String>>,
    resolve_lock: Mutex<()>,
    resolving: AtomicBool,
    dirty: AtomicBool,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ContextInner {
                services: Arc::new(ServiceRegistry::new()),
                events: Arc::new(EventBus::new()),
                specs: RwLock::new(HashMap::new()),
                runtimes: RwLock::new(HashMap::new()),
                fibers: RwLock::new(HashMap::new()),
                scopes: RwLock::new(HashMap::new()),
                current_scope: RwLock::new(None),
                current_isolate: RwLock::new(None),
                resolve_lock: Mutex::new(()),
                resolving: AtomicBool::new(false),
                dirty: AtomicBool::new(false),
            }),
        }
    }

    // ------------------------------------------------------------------
    // Services (ctx.<name>)
    // ------------------------------------------------------------------

    fn scope_key(&self, name: &str) -> ServiceKey {
        let isolate = self
            .inner
            .current_isolate
            .read()
            .unwrap()
            .clone()
            .unwrap_or_default();
        ServiceKey::new(isolate, name)
    }

    /// Provide a service, binding its unregistration to the current plugin's
    /// effect scope. Mirrors `ctx.provide('tools', impl)`.
    pub fn provide<T: Any + Send + Sync>(&self, name: &str, value: T) -> Result<Disposer> {
        let key = self.scope_key(name);
        let disposer = self.inner.services.clone().provide(key, Arc::new(value))?;
        self.inner.dirty.store(true, Ordering::Release);
        Ok(self.bind_or_return(disposer))
    }

    pub fn provide_arc<T: Any + Send + Sync>(&self, name: &str, value: Arc<T>) -> Result<Disposer> {
        let key = self.scope_key(name);
        let disposer = self
            .inner
            .services
            .clone()
            .provide(key, value as ServiceValue)?;
        self.inner.dirty.store(true, Ordering::Release);
        Ok(self.bind_or_return(disposer))
    }

    /// Optional dependency lookup — `ctx.get('metrics')` in Cordis.
    pub fn get<T: Any + Send + Sync>(&self, name: &str) -> Option<Arc<T>> {
        self.inner.services.get_typed(&self.scope_key(name))
    }

    pub fn has_service(&self, name: &str) -> bool {
        self.inner.services.contains(&self.scope_key(name))
    }

    /// Register a service in a specific isolate, outside of any plugin apply.
    pub fn provide_global<T: Any + Send + Sync>(
        &self,
        isolate: &str,
        name: &str,
        value: T,
    ) -> Result<Disposer> {
        let key = ServiceKey::new(isolate, name);
        let d = self.inner.services.clone().provide(key, Arc::new(value))?;
        self.inner.dirty.store(true, Ordering::Release);
        Ok(d)
    }

    /// Inside `apply()` the disposer is bound to the fiber's effect scope.
    /// Outside `apply()` the caller owns it and must fire it explicitly —
    /// this is exactly how `ctx.on()` / `ctx.provide()` behave in Cordis.
    fn bind_or_return(&self, d: Disposer) -> Disposer {
        match self.inner.current_scope.read().unwrap().as_ref() {
            Some(scope) => {
                scope.add(d);
                Disposer::noop()
            }
            None => d,
        }
    }

    fn bind_disposer(&self, d: Disposer) {
        if let Some(scope) = self.inner.current_scope.read().unwrap().as_ref() {
            scope.add(d);
        }
    }

    // ------------------------------------------------------------------
    // Effects (ctx.effect)
    // ------------------------------------------------------------------

    pub fn effect<F: FnOnce() -> Disposer>(&self, f: F) {
        self.bind_disposer(f());
    }

    // ------------------------------------------------------------------
    // Events
    // ------------------------------------------------------------------

    pub fn on(&self, name: &str, handler: Handler) -> Disposer {
        let d = self.inner.events.on(name, handler);
        self.bind_or_return(d)
    }

    pub fn emit(&self, name: &str, p: Payload) {
        self.inner.events.emit(name, p);
    }

    pub fn waterfall(&self, name: &str, p: Payload) -> Payload {
        self.inner.events.waterfall(name, p)
    }

    pub fn serial(&self, name: &str, p: Payload) -> bool {
        self.inner.events.serial(name, p)
    }

    pub fn parallel(&self, name: &str, p: Payload) -> Vec<Outcome> {
        self.inner.events.parallel(name, p)
    }

    pub fn handler_count(&self, name: &str) -> usize {
        self.inner.events.handler_count(name)
    }

    // ------------------------------------------------------------------
    // Plugin tree
    // ------------------------------------------------------------------

    pub fn plugin(&self, runtime: Arc<dyn PluginRuntime>) -> Result<()> {
        let spec = runtime.spec().clone();
        {
            let mut specs = self.inner.specs.write().unwrap();
            if specs.contains_key(&spec.name) {
                return Err(WacError::DuplicatePlugin(spec.name.clone()));
            }
            specs.insert(spec.name.clone(), spec.clone());
        }
        self.inner.fibers.write().unwrap().insert(
            spec.name.clone(),
            Fiber::new(&spec.name, spec.inject, &spec.isolate),
        );
        self.inner
            .runtimes
            .write()
            .unwrap()
            .insert(spec.name.clone(), runtime);
        self.inner.dirty.store(true, Ordering::Release);
        self.resolve()?;
        Ok(())
    }

    /// HMR: dispose the old fiber, load new code, re-run apply — the exact
    /// UNLOADING → DISPOSED → LOADING → ACTIVE path dsh uses.
    pub fn reload(&self, runtime: Arc<dyn PluginRuntime>) -> Result<()> {
        let name = runtime.spec().name.clone();
        if !self.inner.specs.read().unwrap().contains_key(&name) {
            return Err(WacError::PluginNotFound(name));
        }
        self.unplugin(&name)?;
        {
            let mut specs = self.inner.specs.write().unwrap();
            specs.insert(name.clone(), runtime.spec().clone());
        }
        self.inner.fibers.write().unwrap().insert(
            name.clone(),
            Fiber::new(
                &name,
                runtime.spec().inject.clone(),
                &runtime.spec().isolate,
            ),
        );
        self.inner.runtimes.write().unwrap().insert(name, runtime);
        self.inner.dirty.store(true, Ordering::Release);
        self.resolve()?;
        Ok(())
    }

    pub fn unplugin(&self, name: &str) -> Result<()> {
        if !self.inner.specs.read().unwrap().contains_key(name) {
            return Err(WacError::PluginNotFound(name.to_string()));
        }

        let state = self
            .inner
            .fibers
            .read()
            .unwrap()
            .get(name)
            .map(|f| f.state)
            .unwrap_or(FiberState::Disposed);

        if state == FiberState::Active {
            self.deactivate(name)?;
        }

        self.inner.specs.write().unwrap().remove(name);
        self.inner.runtimes.write().unwrap().remove(name);
        self.inner.fibers.write().unwrap().remove(name);
        self.inner.scopes.write().unwrap().remove(name);
        self.inner.dirty.store(true, Ordering::Release);
        self.resolve()?;
        Ok(())
    }

    pub fn fiber_state(&self, name: &str) -> Option<FiberState> {
        self.inner.fibers.read().unwrap().get(name).map(|f| f.state)
    }

    pub fn plugin_names(&self) -> Vec<String> {
        self.inner.specs.read().unwrap().keys().cloned().collect()
    }

    // ------------------------------------------------------------------
    // Dependency resolution (fixed-point over the Fiber state machine)
    // ------------------------------------------------------------------

    fn deps_ready(&self, spec: &PluginSpec) -> bool {
        let isolate = &spec.isolate;
        spec.inject
            .iter()
            .all(|dep| self.inner.services.contains(&ServiceKey::new(isolate, dep)))
    }

    /// Re-evaluate all fibers until a fixed point is reached. Dependencies are
    /// service names; providers register services during their `apply()`, so a
    /// single pass may activate only part of the tree — hence the loop.
    pub fn resolve(&self) -> Result<()> {
        let _guard = self.inner.resolve_lock.lock().unwrap();
        if self.inner.resolving.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        self.inner.dirty.store(true, Ordering::Release);

        let result: Result<()> = loop {
            self.inner.dirty.store(false, Ordering::Release);

            let names: Vec<String> = self.inner.specs.read().unwrap().keys().cloned().collect();
            let mut failure: Option<WacError> = None;

            // Pass 1: unload ACTIVE fibers whose dependencies disappeared.
            for name in &names {
                let (state, spec) = {
                    let fibers = self.inner.fibers.read().unwrap();
                    let specs = self.inner.specs.read().unwrap();
                    match (fibers.get(name), specs.get(name)) {
                        (Some(f), Some(s)) => (f.state, s.clone()),
                        _ => continue,
                    }
                };
                if state == FiberState::Active && !self.deps_ready(&spec) {
                    if let Err(e) = self.deactivate(name) {
                        failure = Some(e);
                        break;
                    }
                    self.inner.dirty.store(true, Ordering::Release);
                }
            }
            if let Some(e) = failure {
                break Err(e);
            }

            // Pass 2: activate fibers whose dependencies are now satisfied.
            for name in &names {
                let (state, spec) = {
                    let fibers = self.inner.fibers.read().unwrap();
                    let specs = self.inner.specs.read().unwrap();
                    match (fibers.get(name), specs.get(name)) {
                        (Some(f), Some(s)) => (f.state, s.clone()),
                        _ => continue,
                    }
                };
                if matches!(
                    state,
                    FiberState::Pending | FiberState::Failed | FiberState::Disposed
                ) && self.deps_ready(&spec)
                {
                    if let Err(e) = self.activate(name) {
                        failure = Some(e);
                        break;
                    }
                    self.inner.dirty.store(true, Ordering::Release);
                }
            }
            if let Some(e) = failure {
                break Err(e);
            }

            // Fixed point reached.
            if !self.inner.dirty.load(Ordering::Acquire) {
                break Ok(());
            }
        };

        self.inner.resolving.store(false, Ordering::Release);
        result
    }

    fn activate(&self, name: &str) -> Result<()> {
        self.set_state(name, FiberState::Loading)?;

        let scope = Arc::new(EffectScope::default());
        self.inner
            .scopes
            .write()
            .unwrap()
            .insert(name.to_string(), Arc::clone(&scope));
        let isolate = self
            .inner
            .specs
            .read()
            .unwrap()
            .get(name)
            .map(|s| s.isolate.clone())
            .unwrap_or_default();

        {
            *self.inner.current_scope.write().unwrap() = Some(Arc::clone(&scope));
            *self.inner.current_isolate.write().unwrap() = Some(isolate);
        }

        let apply_result = self
            .inner
            .runtimes
            .read()
            .unwrap()
            .get(name)
            .ok_or_else(|| WacError::PluginNotFound(name.to_string()))?
            .apply(self);

        *self.inner.current_scope.write().unwrap() = None;
        *self.inner.current_isolate.write().unwrap() = None;

        match apply_result {
            Ok(()) => {
                self.set_state(name, FiberState::Active)?;
                Ok(())
            }
            Err(e) => {
                scope.dispose_all();
                self.inner.scopes.write().unwrap().remove(name);
                self.set_state(name, FiberState::Failed)?;
                Err(e)
            }
        }
    }

    fn deactivate(&self, name: &str) -> Result<()> {
        self.set_state(name, FiberState::Unloading)?;
        if let Some(rt) = self.inner.runtimes.read().unwrap().get(name) {
            rt.dispose()?;
        }
        if let Some(scope) = self.inner.scopes.write().unwrap().remove(name) {
            scope.dispose_all();
        }
        self.set_state(name, FiberState::Disposed)?;
        self.inner.dirty.store(true, Ordering::Release);
        Ok(())
    }

    fn set_state(&self, name: &str, state: FiberState) -> Result<()> {
        let mut fibers = self.inner.fibers.write().unwrap();
        let fiber = fibers
            .get_mut(name)
            .ok_or_else(|| WacError::PluginNotFound(name.to_string()))?;
        if Fiber::validate_transition(fiber.state, state) || fiber.state == state {
            fiber.state = state;
            Ok(())
        } else {
            Err(WacError::Lifecycle(format!(
                "{}: {:?} -> {:?} not allowed",
                name, fiber.state, state
            )))
        }
    }
}
