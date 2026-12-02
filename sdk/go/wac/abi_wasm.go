//go:build wasm

// Package wac: raw Flat ABI imports.
//
// The runtime truth source is sdk/ABI.md: the host injects all 13 functions
// from the import module "wac", and only i32/u32 values cross the boundary.
// A UTF-8 string is passed as a (ptr, len) pair pointing into linear memory.
// Handle 0 always means failure / not found.
//
// Go 1.22 permits bool, int32, uint32, int64, uint64, float32, float64 and
// unsafe.Pointer as //go:wasmimport parameter/result types. uintptr became a
// legal import type only in Go 1.24, so the signatures below express pointers
// as unsafe.Pointer and every length/handle as uint32. This keeps the module
// buildable under the "go 1.22" directive in go.mod while producing the exact
// i32 wire format defined by ABI.md.
package wac

import "unsafe"

//go:wasmimport wac log
func log(ptr unsafe.Pointer, length uint32)

//go:wasmimport wac resource_new
func resource_new(ptr unsafe.Pointer, length uint32) uint32

//go:wasmimport wac resource_len
func resource_len(handle uint32) uint32

//go:wasmimport wac resource_read
func resource_read(handle uint32, out_ptr unsafe.Pointer) uint32

//go:wasmimport wac resource_drop
func resource_drop(handle uint32) uint32

//go:wasmimport wac ring_write
func ring_write(ptr unsafe.Pointer, length uint32) uint32

//go:wasmimport wac ring_read
func ring_read(out_ptr unsafe.Pointer, max uint32) uint32

//go:wasmimport wac provide
func provide(name_ptr unsafe.Pointer, name_len uint32, export_ptr unsafe.Pointer, export_len uint32) uint32

//go:wasmimport wac get
func get(name_ptr unsafe.Pointer, name_len uint32) uint32

//go:wasmimport wac call
func call(service uint32, arg uint32) uint32

//go:wasmimport wac effect
func effect(export_ptr unsafe.Pointer, export_len uint32) uint32

//go:wasmimport wac on
func on(event_ptr unsafe.Pointer, event_len uint32, handler_ptr unsafe.Pointer, handler_len uint32) uint32

//go:wasmimport wac emit
func emit(event_ptr unsafe.Pointer, event_len uint32, arg uint32)
