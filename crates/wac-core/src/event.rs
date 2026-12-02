//! Typed events with the four dispatch modes used by DeepSeek Harness:
//! emit (observe), waterfall (middleware, short-circuitable), parallel, serial.

use crate::effect::Disposer;
use crate::error::Result;
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

pub type Payload = Arc<dyn Any + Send + Sync>;

pub fn payload<T: Send + Sync + 'static>(v: T) -> Payload {
    Arc::new(v)
}

pub fn downcast<T: Send + Sync + 'static>(p: &Payload) -> Option<&T> {
    p.downcast_ref::<T>()
}

pub enum Outcome {
    Pass(Payload),
    Halt(Payload),
}

pub type Handler = Arc<dyn Fn(Payload) -> Outcome + Send + Sync>;

pub fn handler<F>(f: F) -> Handler
where
    F: Fn(Payload) -> Outcome + Send + Sync + 'static,
{
    Arc::new(f)
}

pub struct EventBus {
    handlers: RwLock<HashMap<String, Vec<(u64, Handler)>>>,
    next: AtomicU64,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
            next: AtomicU64::new(0),
        }
    }

    pub fn on(self: &Arc<Self>, name: &str, handler: Handler) -> Disposer {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.handlers
            .write()
            .unwrap()
            .entry(name.to_string())
            .or_default()
            .push((id, handler));

        let bus = Arc::clone(self);
        let event = name.to_string();
        Disposer::new(move || {
            if let Some(list) = bus.handlers.write().unwrap().get_mut(&event) {
                list.retain(|(handler_id, _)| *handler_id != id);
            }
        })
    }

    fn snapshot(&self, name: &str) -> Vec<Handler> {
        self.handlers
            .read()
            .unwrap()
            .get(name)
            .map(|list| list.iter().map(|(_, h)| Arc::clone(h)).collect())
            .unwrap_or_default()
    }

    /// Observe-only. All handlers run; a Halt stops propagation but its result is ignored.
    pub fn emit(&self, name: &str, p: Payload) {
        for h in self.snapshot(name) {
            if matches!(h(Arc::clone(&p)), Outcome::Halt(_)) {
                break;
            }
        }
    }

    /// Middleware chain. Each handler may transform the payload; Halt short-circuits.
    pub fn waterfall(&self, name: &str, p: Payload) -> Payload {
        let mut current = p;
        for h in self.snapshot(name) {
            match h(current) {
                Outcome::Pass(next) => current = next,
                Outcome::Halt(next) => return next,
            }
        }
        current
    }

    /// Run handlers in order; first Halt aborts and returns false.
    pub fn serial(&self, name: &str, p: Payload) -> bool {
        for h in self.snapshot(name) {
            if matches!(h(Arc::clone(&p)), Outcome::Halt(_)) {
                return false;
            }
        }
        true
    }

    /// Run handlers concurrently; collect all outcomes.
    pub fn parallel(&self, name: &str, p: Payload) -> Vec<Outcome> {
        let handlers = self.snapshot(name);
        let mut results = Vec::with_capacity(handlers.len());
        std::thread::scope(|scope| {
            let joins: Vec<_> = handlers
                .iter()
                .map(|h| {
                    let p = Arc::clone(&p);
                    scope.spawn(move || h(p))
                })
                .collect();
            for join in joins {
                if let Ok(outcome) = join.join() {
                    results.push(outcome);
                }
            }
        });
        results
    }

    pub fn handler_count(&self, name: &str) -> usize {
        self.handlers.read().unwrap().get(name).map_or(0, Vec::len)
    }
}

// Keep Result in scope for API consumers that wrap event dispatch.
pub type EventResult = Result<()>;
