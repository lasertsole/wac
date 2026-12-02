//! Service registry — Cordis `ctx.<name>` services, with isolate scoping.

use crate::effect::Disposer;
use crate::error::{Result, WacError};
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub type ServiceValue = Arc<dyn Any + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceKey {
    pub isolate: String,
    pub name: String,
}

impl ServiceKey {
    pub fn new(isolate: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            isolate: isolate.into(),
            name: name.into(),
        }
    }

    pub fn global(name: impl Into<String>) -> Self {
        Self::new("", name)
    }
}

pub struct ServiceRegistry {
    services: RwLock<HashMap<ServiceKey, ServiceValue>>,
}

impl Default for ServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self {
            services: RwLock::new(HashMap::new()),
        }
    }

    /// Register a service. Returns a disposer that unregisters it — Cordis
    /// treats service provision as a reversible effect, so removing a provider
    /// automatically invalidates consumers that inject it.
    pub fn provide(self: &Arc<Self>, key: ServiceKey, value: ServiceValue) -> Result<Disposer> {
        {
            let mut services = self.services.write().unwrap();
            if services.contains_key(&key) {
                return Err(WacError::DuplicateService(format!(
                    "{}/{}",
                    key.isolate, key.name
                )));
            }
            services.insert(key.clone(), value);
        }

        let registry = Arc::clone(self);
        Ok(Disposer::new(move || {
            registry.services.write().unwrap().remove(&key);
        }))
    }

    pub fn get(&self, key: &ServiceKey) -> Option<ServiceValue> {
        self.services.read().unwrap().get(key).cloned()
    }

    pub fn get_typed<T: Send + Sync + 'static>(&self, key: &ServiceKey) -> Option<Arc<T>> {
        self.get(key)?.downcast::<T>().ok()
    }

    pub fn contains(&self, key: &ServiceKey) -> bool {
        self.services.read().unwrap().contains_key(key)
    }

    pub fn remove(&self, key: &ServiceKey) {
        self.services.write().unwrap().remove(key);
    }

    pub fn keys(&self) -> Vec<ServiceKey> {
        self.services.read().unwrap().keys().cloned().collect()
    }
}
