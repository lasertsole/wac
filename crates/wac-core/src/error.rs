use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WacError {
    ServiceNotFound(String),
    DuplicateService(String),
    DuplicatePlugin(String),
    PluginNotFound(String),
    DependencyCycle(Vec<String>),
    Lifecycle(String),
    Wasm(String),
    Config(String),
}

impl fmt::Display for WacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ServiceNotFound(s) => write!(f, "service not found: {s}"),
            Self::DuplicateService(s) => write!(f, "service already provided: {s}"),
            Self::DuplicatePlugin(s) => write!(f, "plugin already registered: {s}"),
            Self::PluginNotFound(s) => write!(f, "plugin not registered: {s}"),
            Self::DependencyCycle(c) => write!(f, "dependency cycle: {}", c.join(" -> ")),
            Self::Lifecycle(s) => write!(f, "lifecycle error: {s}"),
            Self::Wasm(s) => write!(f, "wasm error: {s}"),
            Self::Config(s) => write!(f, "config error: {s}"),
        }
    }
}

impl std::error::Error for WacError {}

pub type Result<T> = std::result::Result<T, WacError>;
