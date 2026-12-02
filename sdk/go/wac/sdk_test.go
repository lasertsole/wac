package wac_test

import (
	"bytes"
	"testing"
	"unsafe"

	"github.com/lasertsole/wac/sdk/go/wac"
)

func setup(t *testing.T) {
	t.Helper()
	wac.ResetMock()
	t.Cleanup(wac.ResetMock)
}

func TestLogEncoding(t *testing.T) {
	setup(t)

	wac.Log("hello")
	if got := string(wac.Calls.LogData); got != "hello" {
		t.Errorf("log bytes = %q, want %q", got, "hello")
	}

	wac.Log("你好")
	if !bytes.Equal(wac.Calls.LogData, []byte("你好")) {
		t.Errorf("log bytes = %q, want UTF-8 of 你好", wac.Calls.LogData)
	}

	wac.Log("")
	if len(wac.Calls.LogData) != 0 {
		t.Errorf("empty log bytes = %q, want empty", wac.Calls.LogData)
	}
}

func TestResourceNew(t *testing.T) {
	setup(t)
	wac.Results.ResourceNew = 7

	if got := wac.ResourceNew([]byte("payload")); got != 7 {
		t.Errorf("ResourceNew = %d, want 7", got)
	}
	if got := string(wac.Calls.ResourceNewData); got != "payload" {
		t.Errorf("resource_new bytes = %q, want %q", got, "payload")
	}

	wac.ResourceNew([]byte("é"))
	if !bytes.Equal(wac.Calls.ResourceNewData, []byte("é")) {
		t.Errorf("resource_new bytes = %q, want UTF-8 of e-acute", wac.Calls.ResourceNewData)
	}

	wac.ResourceNew(nil)
	if len(wac.Calls.ResourceNewData) != 0 {
		t.Errorf("nil resource_new bytes = %q, want empty", wac.Calls.ResourceNewData)
	}
}

func TestResourceLen(t *testing.T) {
	setup(t)
	wac.Results.ResourceLen = 12

	if got := wac.ResourceLen(3); got != 12 {
		t.Errorf("ResourceLen = %d, want 12", got)
	}
	if got := wac.Calls.ResourceLenHandle; got != 3 {
		t.Errorf("resource_len handle = %d, want 3", got)
	}

	wac.Results.ResourceLen = 0
	if got := wac.ResourceLen(99); got != 0 {
		t.Errorf("ResourceLen = %d, want 0", got)
	}
}

func TestResourceRead(t *testing.T) {
	setup(t)
	out := make([]byte, 8)
	wac.Hooks.ResourceRead = func(handle uint32, out_ptr unsafe.Pointer) uint32 {
		if handle != 5 {
			t.Errorf("resource_read handle = %d, want 5", handle)
		}
		copy(unsafe.Slice((*byte)(out_ptr), len(out)), []byte("abc"))
		return 3
	}

	if got := wac.ResourceRead(5, out); got != 3 {
		t.Errorf("ResourceRead = %d, want 3", got)
	}
	if got := wac.Calls.ResourceReadHandle; got != 5 {
		t.Errorf("resource_read recorded handle = %d, want 5", got)
	}
	if got := string(out[:3]); got != "abc" {
		t.Errorf("out = %q, want %q", got, "abc")
	}

	wac.ResetMock()
	if got := wac.ResourceRead(5, nil); got != 0 {
		t.Errorf("ResourceRead with empty out = %d, want 0", got)
	}
	if got := wac.Calls.ResourceReadHandle; got != 0 {
		t.Errorf("resource_read must not be called for empty out, got handle %d", got)
	}
}

func TestResourceDrop(t *testing.T) {
	setup(t)
	wac.Results.ResourceDrop = 1

	if got := wac.ResourceDrop(6); got != 1 {
		t.Errorf("ResourceDrop = %d, want 1", got)
	}
	if got := wac.Calls.ResourceDropHandle; got != 6 {
		t.Errorf("resource_drop handle = %d, want 6", got)
	}

	wac.Results.ResourceDrop = 0
	if got := wac.ResourceDrop(0); got != 0 {
		t.Errorf("ResourceDrop(0) = %d, want 0", got)
	}
}

func TestProvide(t *testing.T) {
	setup(t)
	wac.Results.Provide = 77

	if got := wac.Provide("echo", "echoFn"); got != 77 {
		t.Errorf("Provide = %d, want 77", got)
	}
	if got := string(wac.Calls.ProvideName); got != "echo" {
		t.Errorf("provide name = %q, want %q", got, "echo")
	}
	if got := string(wac.Calls.ProvideExport); got != "echoFn" {
		t.Errorf("provide export = %q, want %q", got, "echoFn")
	}

	wac.Provide("工具", "impl")
	if !bytes.Equal(wac.Calls.ProvideName, []byte("工具")) {
		t.Errorf("provide name bytes = %q, want UTF-8 of 工具", wac.Calls.ProvideName)
	}
	if !bytes.Equal(wac.Calls.ProvideExport, []byte("impl")) {
		t.Errorf("provide export bytes = %q, want impl", wac.Calls.ProvideExport)
	}

	wac.Results.Provide = 0
	if got := wac.Provide("echo", "echoFn"); got != 0 {
		t.Errorf("Provide on duplicate = %d, want 0", got)
	}
}

func TestGet(t *testing.T) {
	setup(t)
	wac.Results.Get = 88

	if got := wac.Get("echo"); got != 88 {
		t.Errorf("Get = %d, want 88", got)
	}
	if got := string(wac.Calls.GetName); got != "echo" {
		t.Errorf("get name = %q, want %q", got, "echo")
	}

	wac.Get("服务")
	if !bytes.Equal(wac.Calls.GetName, []byte("服务")) {
		t.Errorf("get name bytes = %q, want UTF-8 of 服务", wac.Calls.GetName)
	}

	wac.Results.Get = 0
	if got := wac.Get("missing"); got != 0 {
		t.Errorf("Get missing = %d, want 0", got)
	}
}

func TestCall(t *testing.T) {
	setup(t)
	wac.Results.Call = 99

	if got := wac.Call(11, 22); got != 99 {
		t.Errorf("Call = %d, want 99", got)
	}
	if got := wac.Calls.CallService; got != 11 {
		t.Errorf("call service = %d, want 11", got)
	}
	if got := wac.Calls.CallArg; got != 22 {
		t.Errorf("call arg = %d, want 22", got)
	}

	wac.Results.Call = 0
	if got := wac.Call(0, 0); got != 0 {
		t.Errorf("Call failure = %d, want 0", got)
	}
}

func TestEffect(t *testing.T) {
	setup(t)
	wac.Results.Effect = 0

	if got := wac.Effect("cleanup"); got != 0 {
		t.Errorf("Effect = %d, want 0", got)
	}
	if got := string(wac.Calls.EffectExport); got != "cleanup" {
		t.Errorf("effect export = %q, want %q", got, "cleanup")
	}

	wac.Results.Effect = 1
	if got := wac.Effect("清理"); got != 1 {
		t.Errorf("Effect = %d, want 1", got)
	}
	if !bytes.Equal(wac.Calls.EffectExport, []byte("清理")) {
		t.Errorf("effect export bytes = %q, want UTF-8 of 清理", wac.Calls.EffectExport)
	}
}

func TestOn(t *testing.T) {
	setup(t)
	wac.Results.On = 1

	if got := wac.On("turn", "handler"); got != 1 {
		t.Errorf("On = %d, want 1", got)
	}
	if got := string(wac.Calls.OnEvent); got != "turn" {
		t.Errorf("on event = %q, want %q", got, "turn")
	}
	if got := string(wac.Calls.OnHandler); got != "handler" {
		t.Errorf("on handler = %q, want %q", got, "handler")
	}

	wac.On("事件", "处理")
	if !bytes.Equal(wac.Calls.OnEvent, []byte("事件")) {
		t.Errorf("on event bytes = %q, want UTF-8 of 事件", wac.Calls.OnEvent)
	}
	if !bytes.Equal(wac.Calls.OnHandler, []byte("处理")) {
		t.Errorf("on handler bytes = %q, want UTF-8 of 处理", wac.Calls.OnHandler)
	}
}

func TestEmit(t *testing.T) {
	setup(t)

	wac.Emit("turn", 33)
	if got := string(wac.Calls.EmitEvent); got != "turn" {
		t.Errorf("emit event = %q, want %q", got, "turn")
	}
	if got := wac.Calls.EmitArg; got != 33 {
		t.Errorf("emit arg = %d, want 33", got)
	}

	wac.Emit("事件", 0)
	if !bytes.Equal(wac.Calls.EmitEvent, []byte("事件")) {
		t.Errorf("emit event bytes = %q, want UTF-8 of 事件", wac.Calls.EmitEvent)
	}
	if got := wac.Calls.EmitArg; got != 0 {
		t.Errorf("emit arg = %d, want 0", got)
	}
}

func TestRingWrite(t *testing.T) {
	setup(t)
	wac.Results.RingWrite = 4

	if got := wac.RingWrite([]byte("ring")); got != 4 {
		t.Errorf("RingWrite = %d, want 4", got)
	}
	if got := string(wac.Calls.RingWriteData); got != "ring" {
		t.Errorf("ring_write bytes = %q, want %q", got, "ring")
	}

	wac.RingWrite([]byte("数据"))
	if !bytes.Equal(wac.Calls.RingWriteData, []byte("数据")) {
		t.Errorf("ring_write bytes = %q, want UTF-8 of 数据", wac.Calls.RingWriteData)
	}
}

func TestRingRead(t *testing.T) {
	setup(t)
	out := make([]byte, 16)
	wac.Hooks.RingRead = func(out_ptr unsafe.Pointer, max uint32) uint32 {
		if max != uint32(len(out)) {
			t.Errorf("ring_read max = %d, want %d", max, len(out))
		}
		copy(unsafe.Slice((*byte)(out_ptr), int(max)), []byte("data"))
		return 4
	}

	if got := wac.RingRead(out); got != 4 {
		t.Errorf("RingRead = %d, want 4", got)
	}
	if got := wac.Calls.RingReadMax; got != 16 {
		t.Errorf("ring_read max = %d, want 16", got)
	}
	if got := string(out[:4]); got != "data" {
		t.Errorf("out = %q, want %q", got, "data")
	}

	wac.ResetMock()
	if got := wac.RingRead(nil); got != 0 {
		t.Errorf("RingRead with empty out = %d, want 0", got)
	}
	if got := wac.Calls.RingReadMax; got != 0 {
		t.Errorf("ring_read must not be called for empty out, got max %d", got)
	}
}
