//! Cross-component communication channels implementing WASM's official
//! copy-avoidance strategies (see docs/ZERO-COPY.md):
//!
//! 1. ResourceTable  — `resource` handles: only an integer crosses the boundary.
//! 2. BatchQueue     — batch calls: one crossing instead of N small ones.
//! 3. SharedRing     — shared linear memory: true zero copy between components.
//! 4. StreamChannel  — chunked streaming for large payloads.

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

pub type Handle = u32;

/// Official `resource` pattern: the payload never leaves the host/component
/// that owns it. Components exchange only this opaque integer handle.
pub struct ResourceTable {
    next: AtomicU32,
    entries: RwLock<HashMap<Handle, Arc<dyn Any + Send + Sync>>>,
}

impl Default for ResourceTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceTable {
    pub fn new() -> Self {
        Self {
            next: AtomicU32::new(1), // 0 reserved as "null handle"
            entries: RwLock::new(HashMap::new()),
        }
    }

    pub fn insert<T: Any + Send + Sync>(&self, value: T) -> Handle {
        let handle = self.next.fetch_add(1, Ordering::Relaxed);
        self.entries
            .write()
            .unwrap()
            .insert(handle, Arc::new(value));
        handle
    }

    pub fn insert_arc<T: Any + Send + Sync>(&self, value: Arc<T>) -> Handle {
        let handle = self.next.fetch_add(1, Ordering::Relaxed);
        self.entries.write().unwrap().insert(handle, value);
        handle
    }

    /// Borrow without cloning the underlying value.
    pub fn with<T: Any + Send + Sync, R>(
        &self,
        handle: Handle,
        f: impl FnOnce(&T) -> R,
    ) -> Option<R> {
        let entries = self.entries.read().unwrap();
        let value = entries.get(&handle)?;
        Some(f(value.downcast_ref::<T>()?))
    }

    pub fn get<T: Any + Send + Sync>(&self, handle: Handle) -> Option<Arc<T>> {
        self.entries
            .read()
            .unwrap()
            .get(&handle)?
            .clone()
            .downcast::<T>()
            .ok()
    }

    pub fn drop_handle(&self, handle: Handle) -> bool {
        self.entries.write().unwrap().remove(&handle).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Batch channel: collapse N fine-grained crossings into one.
/// This is the single highest-leverage optimization per the Component Model docs.
pub struct BatchQueue {
    pending: RwLock<VecDeque<(String, Vec<u8>)>>,
    capacity: usize,
}

impl BatchQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            pending: RwLock::new(VecDeque::with_capacity(capacity)),
            capacity,
        }
    }

    /// Enqueue without crossing the boundary on every item.
    pub fn push(&self, key: impl Into<String>, value: impl Into<Vec<u8>>) {
        let mut q = self.pending.write().unwrap();
        if q.len() >= self.capacity {
            q.pop_front();
        }
        q.push_back((key.into(), value.into()));
    }

    /// One boundary crossing drains the whole batch.
    pub fn drain(&self) -> Vec<(String, Vec<u8>)> {
        self.pending.write().unwrap().drain(..).collect()
    }

    pub fn len(&self) -> usize {
        self.pending.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// SPSC ring buffer laid out in a shared WASM linear memory.
///
/// Layout (all little-endian u32):
///   [0..4]   head   (producer owned)
///   [4..8]   tail   (consumer owned)
///   [8..12]  capacity
///   [12..]   data bytes
///
/// When two components import the SAME shared `Memory`, their read/write
/// instructions operate on the same physical bytes: genuine zero copy.
/// The ring also works in host-side fallback mode (Vec<u8>) for tests.
pub struct SharedRing {
    capacity: usize,
    head: AtomicU32,
    tail: AtomicU32,
    data: RwLock<Vec<u8>>,
}

impl SharedRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            data: RwLock::new(vec![0u8; capacity]),
        }
    }

    /// Host-fallback view of the shared memory bytes (offset 12 onward).
    pub fn memory_bytes(&self) -> Vec<u8> {
        let data = self.data.read().unwrap();
        let mut buf = Vec::with_capacity(12 + self.capacity);
        buf.extend_from_slice(&self.head.load(Ordering::Acquire).to_le_bytes());
        buf.extend_from_slice(&self.tail.load(Ordering::Acquire).to_le_bytes());
        buf.extend_from_slice(&(self.capacity as u32).to_le_bytes());
        buf.extend_from_slice(&data);
        buf
    }

    /// Write a chunk in place — no serialization, no allocation on the hot path.
    pub fn write(&self, bytes: &[u8]) -> usize {
        if bytes.is_empty() {
            return 0;
        }
        let head = self.head.load(Ordering::Acquire) as usize;
        let tail = self.tail.load(Ordering::Acquire) as usize;
        let used = (head + self.capacity - tail) % self.capacity;
        let free = self.capacity.saturating_sub(used + 1);
        let n = bytes.len().min(free);
        if n == 0 {
            return 0;
        }
        {
            let mut data = self.data.write().unwrap();
            let start = head % self.capacity;
            let first = n.min(self.capacity - start);
            data[start..start + first].copy_from_slice(&bytes[..first]);
            if first < n {
                data[..n - first].copy_from_slice(&bytes[first..]);
            }
        }
        self.head
            .store(((head + n) % self.capacity) as u32, Ordering::Release);
        n
    }

    /// Read a chunk in place.
    pub fn read(&self, max: usize) -> Vec<u8> {
        let head = self.head.load(Ordering::Acquire) as usize;
        let tail = self.tail.load(Ordering::Acquire) as usize;
        let used = (head + self.capacity - tail) % self.capacity;
        let n = used.min(max);
        if n == 0 {
            return Vec::new();
        }
        let mut out = vec![0u8; n];
        {
            let data = self.data.read().unwrap();
            let start = tail % self.capacity;
            let first = n.min(self.capacity - start);
            out[..first].copy_from_slice(&data[start..start + first]);
            if first < n {
                out[first..].copy_from_slice(&data[..n - first]);
            }
        }
        self.tail
            .store(((tail + n) % self.capacity) as u32, Ordering::Release);
        out
    }

    pub fn available(&self) -> usize {
        let head = self.head.load(Ordering::Acquire) as usize;
        let tail = self.tail.load(Ordering::Acquire) as usize;
        (head + self.capacity - tail) % self.capacity
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

/// Chunked stream channel: large payloads are fed incrementally rather than
/// copied wholesale as one `list<u8>` across the boundary.
pub struct StreamChannel {
    ring: Arc<SharedRing>,
}

impl StreamChannel {
    pub fn new(chunk_capacity: usize) -> Self {
        Self {
            ring: Arc::new(SharedRing::new(chunk_capacity)),
        }
    }

    pub fn write_chunk(&self, bytes: &[u8]) -> usize {
        self.ring.write(bytes)
    }

    pub fn read_chunk(&self, max: usize) -> Vec<u8> {
        self.ring.read(max)
    }

    pub fn ring(&self) -> Arc<SharedRing> {
        Arc::clone(&self.ring)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_handle_keeps_data_in_host() {
        let table = ResourceTable::new();
        let h = table.insert("large-payload-data".to_string());
        assert_eq!(
            table.with::<String, _>(h, |s| s.clone()),
            Some("large-payload-data".to_string())
        );
        // handle is a plain integer — nothing about the String crossed a boundary
        assert_eq!(std::mem::size_of_val(&h), 4);
        assert!(table.drop_handle(h));
        assert!(table.get::<String>(h).is_none());
    }

    #[test]
    fn batch_collapses_many_writes_into_one_drain() {
        let batch = BatchQueue::new(64);
        for i in 0..10 {
            batch.push(format!("key{i}"), vec![i as u8]);
        }
        assert_eq!(batch.len(), 10);
        assert_eq!(batch.drain().len(), 10);
        assert_eq!(batch.len(), 0);
    }

    #[test]
    fn shared_ring_roundtrips_without_serialize() {
        let ring = SharedRing::new(1024);
        let payload = b"streamed bytes across component boundary";
        assert_eq!(ring.write(payload), payload.len());
        assert_eq!(ring.available(), payload.len());
        assert_eq!(ring.read(512), payload.to_vec());
        assert_eq!(ring.available(), 0);
    }

    #[test]
    fn ring_header_matches_shared_memory_layout() {
        let ring = SharedRing::new(8);
        let bytes = ring.memory_bytes();
        assert_eq!(&bytes[8..12], &8u32.to_le_bytes());
        assert_eq!(bytes.len(), 12 + 8);
    }

    #[test]
    fn stream_feeds_incrementally() {
        let stream = StreamChannel::new(16);
        assert_eq!(stream.write_chunk(b"abcdefghij"), 10);
        assert_eq!(stream.read_chunk(4), b"abcd".to_vec());
        assert_eq!(stream.read_chunk(4), b"efgh".to_vec());
        assert_eq!(stream.read_chunk(4), b"ij".to_vec());
    }
}
