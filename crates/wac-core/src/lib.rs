//! wac-core — Cordis-equivalent semantic core, runtime-agnostic.
//!
//! Mirrors DeepSeek Harness / Koishi Cordis primitives:
//! - Context: aggregate facade (`ctx.tools`, `ctx.on`, `ctx.effect`)
//! - Service: injectable capability with isolate scoping
//! - inject: dependency declaration; apply() runs only when deps are ready
//! - effect: reversible side effects, unwound on unload
//! - Fiber: PENDING → LOADING → ACTIVE → UNLOADING → DISPOSED (→ FAILED)
//! - EventBus: emit / waterfall / parallel / serial

pub mod context;
pub mod effect;
pub mod error;
pub mod event;
pub mod fiber;
pub mod plugin;
pub mod service;

pub use context::Context;
pub use effect::Disposer;
pub use error::{Result, WacError};
pub use event::{Outcome, Payload};
pub use fiber::FiberState;
pub use plugin::{NativePlugin, PluginRuntime, PluginSpec};
pub use service::ServiceKey;
