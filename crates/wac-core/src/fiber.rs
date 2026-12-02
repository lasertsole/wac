//! Fiber — Cordis plugin lifecycle state machine.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiberState {
    Pending,
    Loading,
    Active,
    Unloading,
    Disposed,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Fiber {
    pub name: String,
    pub state: FiberState,
    pub inject: Vec<String>,
    pub isolate: String,
}

impl Fiber {
    pub fn new(name: impl Into<String>, inject: Vec<String>, isolate: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: FiberState::Pending,
            inject,
            isolate: isolate.into(),
        }
    }

    pub fn validate_transition(from: FiberState, to: FiberState) -> bool {
        use FiberState::*;
        matches!(
            (from, to),
            (Pending, Loading)
                | (Loading, Active)
                | (Loading, Failed)
                | (Active, Unloading)
                | (Unloading, Disposed)
                | (Disposed, Loading)
                | (Failed, Loading)
        )
    }
}
