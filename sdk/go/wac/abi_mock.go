//go:build !wasm

// Native stand-ins for the 13 Flat ABI imports declared in abi_wasm.go.
// They let "go test" exercise the high-level SDK without a wasm runtime.
// Every hook receives bytes copied out of the simulated linear memory, so a
// test may safely retain the arguments after the call returns.
package wac

import "unsafe"

// MockHooks are global overrides for the native imports. A nil hook falls
// back to the matching field of Results.
type MockHooks struct {
	Log          func(data []byte)
	ResourceNew  func(data []byte) uint32
	ResourceLen  func(handle uint32) uint32
	ResourceRead func(handle uint32, outPtr unsafe.Pointer) uint32
	ResourceDrop func(handle uint32) uint32
	RingWrite    func(data []byte) uint32
	RingRead     func(outPtr unsafe.Pointer, max uint32) uint32
	Provide      func(name []byte, exportFn []byte) uint32
	Get          func(name []byte) uint32
	Call         func(service uint32, arg uint32) uint32
	Effect       func(exportFn []byte) uint32
	On           func(event []byte, handler []byte) uint32
	Emit         func(event []byte, arg uint32)
}

// MockResults configures the return value of each native import when its
// hook is nil. Zero models the ABI's failure / not-found handle.
type MockResults struct {
	ResourceNew  uint32
	ResourceLen  uint32
	ResourceRead uint32
	ResourceDrop uint32
	RingWrite    uint32
	RingRead     uint32
	Provide      uint32
	Get          uint32
	Call         uint32
	Effect       uint32
	On           uint32
}

// MockCalls records the decoded arguments of the most recent import call.
type MockCalls struct {
	LogData            []byte
	ResourceNewData    []byte
	ResourceLenHandle  uint32
	ResourceReadHandle uint32
	ResourceDropHandle uint32
	RingWriteData      []byte
	RingReadMax        uint32
	ProvideName        []byte
	ProvideExport      []byte
	GetName            []byte
	CallService        uint32
	CallArg            uint32
	EffectExport       []byte
	OnEvent            []byte
	OnHandler          []byte
	EmitEvent          []byte
	EmitArg            uint32
}

var (
	Hooks   MockHooks
	Results MockResults
	Calls   MockCalls
)

// ResetMock restores hooks, results and recorded calls to their zero values.
func ResetMock() {
	Hooks = MockHooks{}
	Results = MockResults{}
	Calls = MockCalls{}
}

func mockBytes(ptr unsafe.Pointer, length uint32) []byte {
	if ptr == nil || length == 0 {
		return []byte{}
	}
	return append([]byte(nil), unsafe.Slice((*byte)(ptr), int(length))...)
}

func log(ptr unsafe.Pointer, length uint32) {
	data := mockBytes(ptr, length)
	Calls.LogData = data
	if Hooks.Log != nil {
		Hooks.Log(data)
	}
}

func resource_new(ptr unsafe.Pointer, length uint32) uint32 {
	data := mockBytes(ptr, length)
	Calls.ResourceNewData = data
	if Hooks.ResourceNew != nil {
		return Hooks.ResourceNew(data)
	}
	return Results.ResourceNew
}

func resource_len(handle uint32) uint32 {
	Calls.ResourceLenHandle = handle
	if Hooks.ResourceLen != nil {
		return Hooks.ResourceLen(handle)
	}
	return Results.ResourceLen
}

func resource_read(handle uint32, out_ptr unsafe.Pointer) uint32 {
	Calls.ResourceReadHandle = handle
	if Hooks.ResourceRead != nil {
		return Hooks.ResourceRead(handle, out_ptr)
	}
	return Results.ResourceRead
}

func resource_drop(handle uint32) uint32 {
	Calls.ResourceDropHandle = handle
	if Hooks.ResourceDrop != nil {
		return Hooks.ResourceDrop(handle)
	}
	return Results.ResourceDrop
}

func ring_write(ptr unsafe.Pointer, length uint32) uint32 {
	data := mockBytes(ptr, length)
	Calls.RingWriteData = data
	if Hooks.RingWrite != nil {
		return Hooks.RingWrite(data)
	}
	return Results.RingWrite
}

func ring_read(out_ptr unsafe.Pointer, max uint32) uint32 {
	Calls.RingReadMax = max
	if Hooks.RingRead != nil {
		return Hooks.RingRead(out_ptr, max)
	}
	return Results.RingRead
}

func provide(name_ptr unsafe.Pointer, name_len uint32, export_ptr unsafe.Pointer, export_len uint32) uint32 {
	name := mockBytes(name_ptr, name_len)
	exportFn := mockBytes(export_ptr, export_len)
	Calls.ProvideName = name
	Calls.ProvideExport = exportFn
	if Hooks.Provide != nil {
		return Hooks.Provide(name, exportFn)
	}
	return Results.Provide
}

func get(name_ptr unsafe.Pointer, name_len uint32) uint32 {
	name := mockBytes(name_ptr, name_len)
	Calls.GetName = name
	if Hooks.Get != nil {
		return Hooks.Get(name)
	}
	return Results.Get
}

func call(service uint32, arg uint32) uint32 {
	Calls.CallService = service
	Calls.CallArg = arg
	if Hooks.Call != nil {
		return Hooks.Call(service, arg)
	}
	return Results.Call
}

func effect(export_ptr unsafe.Pointer, export_len uint32) uint32 {
	exportFn := mockBytes(export_ptr, export_len)
	Calls.EffectExport = exportFn
	if Hooks.Effect != nil {
		return Hooks.Effect(exportFn)
	}
	return Results.Effect
}

func on(event_ptr unsafe.Pointer, event_len uint32, handler_ptr unsafe.Pointer, handler_len uint32) uint32 {
	event := mockBytes(event_ptr, event_len)
	handler := mockBytes(handler_ptr, handler_len)
	Calls.OnEvent = event
	Calls.OnHandler = handler
	if Hooks.On != nil {
		return Hooks.On(event, handler)
	}
	return Results.On
}

func emit(event_ptr unsafe.Pointer, event_len uint32, arg uint32) {
	event := mockBytes(event_ptr, event_len)
	Calls.EmitEvent = event
	Calls.EmitArg = arg
	if Hooks.Emit != nil {
		Hooks.Emit(event, arg)
	}
}
