//! Reversible side effects — the Cordis `ctx.effect()` primitive.
//! Every registration through a Context is paired with a disposer; unloading
//! a plugin replays these disposers in reverse order, like stack unwinding.

use std::sync::Mutex;

pub struct Disposer {
    f: Option<Box<dyn FnOnce() + Send + 'static>>,
}

impl Disposer {
    pub fn new<F: FnOnce() + Send + 'static>(f: F) -> Self {
        Self {
            f: Some(Box::new(f)),
        }
    }

    pub fn noop() -> Self {
        Self { f: None }
    }

    pub fn fire(mut self) {
        if let Some(f) = self.f.take() {
            f();
        }
    }
}

impl Drop for Disposer {
    fn drop(&mut self) {
        if let Some(f) = self.f.take() {
            f();
        }
    }
}

/// Scope owned by one Fiber. Collects disposers created during `apply()`.
#[derive(Default)]
pub struct EffectScope {
    disposers: Mutex<Vec<Disposer>>,
}

impl EffectScope {
    pub fn add(&self, d: Disposer) {
        self.disposers.lock().unwrap().push(d);
    }

    pub fn effect<F: FnOnce() -> Disposer>(&self, f: F) {
        self.add(f());
    }

    /// Unwind in reverse registration order.
    pub fn dispose_all(&self) {
        let drained: Vec<Disposer> = self.disposers.lock().unwrap().drain(..).collect();
        for d in drained.into_iter().rev() {
            d.fire();
        }
    }
}

impl Drop for EffectScope {
    fn drop(&mut self) {
        self.dispose_all();
    }
}
