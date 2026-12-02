// Package wac is the Go SDK for the current wac runtime contract.
//
// sdk/ABI.md is the runtime truth source: the host injects the Flat ABI
// imports from the module "wac" and crosses the boundary with i32/u32 only.
// This file holds the high-level API; strings are encoded as UTF-8 (ptr, len)
// pairs, handles are uint32, and 0 means failure / not found.
// It uses no syscall or filesystem APIs, so it works unchanged in wasm.
package wac

import "unsafe"

var zeroByte byte

// ptrOf returns a linear-memory pointer to the first byte of b. An empty
// slice still yields a valid address because the host may read a (ptr, 0)
// pair; zeroByte provides that stable address.
func ptrOf(b []byte) unsafe.Pointer {
	if len(b) == 0 {
		return unsafe.Pointer(&zeroByte)
	}
	return unsafe.Pointer(&b[0])
}

// Log writes a diagnostic message, equivalent to ctx.logger.info.
func Log(msg string) {
	b := []byte(msg)
	log(ptrOf(b), uint32(len(b)))
}

// ResourceNew wraps UTF-8 bytes into a host resource handle (0 on failure).
func ResourceNew(data []byte) uint32 {
	return resource_new(ptrOf(data), uint32(len(data)))
}

// ResourceLen returns the payload byte length, or 0 for an invalid handle.
func ResourceLen(handle uint32) uint32 {
	return resource_len(handle)
}

// ResourceRead copies the payload into out and returns the byte count. The
// caller must size out to at least ResourceLen(handle) bytes.
func ResourceRead(handle uint32, out []byte) uint32 {
	if len(out) == 0 {
		return 0
	}
	return resource_read(handle, unsafe.Pointer(&out[0]))
}

// ResourceDrop releases a handle; a non-zero return means success.
func ResourceDrop(handle uint32) uint32 {
	return resource_drop(handle)
}

// Provide registers a plugin export as a callable service and returns its
// handle (0 on duplicate or failure).
func Provide(name string, exportFn string) uint32 {
	n := []byte(name)
	e := []byte(exportFn)
	return provide(ptrOf(n), uint32(len(n)), ptrOf(e), uint32(len(e)))
}

// Get resolves a service by name; 0 means not ready / not found.
func Get(name string) uint32 {
	n := []byte(name)
	return get(ptrOf(n), uint32(len(n)))
}

// Call invokes a provider export with an argument handle and returns a
// result handle.
func Call(service uint32, arg uint32) uint32 {
	return call(service, arg)
}

// Effect registers a cleanup export called when the plugin is unloaded.
func Effect(exportFn string) uint32 {
	e := []byte(exportFn)
	return effect(ptrOf(e), uint32(len(e)))
}

// On registers an event handler export and returns a registration result.
func On(event string, handler string) uint32 {
	ev := []byte(event)
	h := []byte(handler)
	return on(ptrOf(ev), uint32(len(ev)), ptrOf(h), uint32(len(h)))
}

// Emit publishes a payload handle on the event bus.
func Emit(event string, arg uint32) {
	ev := []byte(event)
	emit(ptrOf(ev), uint32(len(ev)), arg)
}

// RingWrite writes bytes to the shared ring and returns the byte count.
func RingWrite(data []byte) uint32 {
	return ring_write(ptrOf(data), uint32(len(data)))
}

// RingRead reads up to len(out) bytes from the shared ring into out and
// returns the byte count actually written.
func RingRead(out []byte) uint32 {
	if len(out) == 0 {
		return 0
	}
	return ring_read(unsafe.Pointer(&out[0]), uint32(len(out)))
}
