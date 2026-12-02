// Flat ABI imports for the current wac-host runtime (see sdk/ABI.md).
//
// The import module name is "wac". Every string crossing the boundary is a
// UTF-8 byte buffer plus an explicit (offset, len); handles are uint and the
// value 0 means failure or "not ready".
//
// On native targets the imports resolve to libwac.so (see tests/Native). For
// NativeAOT-wasm the situation is different: a custom wasm import module name
// is only emitted when [WasmImportLinkage] is present, and that attribute is
// available from .NET 9 onward. It is therefore applied only under the WASM
// symbol. Without it, the linker would use its default module name instead
// of "wac" and instantiation would fail. The wasm path needs an external
// import bridge and is experimental; native tests never define WASM.

using System;
using System.Runtime.InteropServices;

namespace WacSdk;

internal static class NativeMethods
{
    // --- raw Flat ABI imports ------------------------------------------
    // Pointers are IntPtr: the managed side pins a byte[] and computes the
    // address of (buffer, offset) before calling. This keeps the marshalled
    // signature exactly (ptr, len) / (handle, ptr) with no hidden arguments.
    [DllImport("wac", EntryPoint = "log", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern void raw_log(IntPtr ptr, int len);

    [DllImport("wac", EntryPoint = "resource_new", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_resource_new(IntPtr ptr, int len);

    [DllImport("wac", EntryPoint = "resource_len", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern int raw_resource_len(uint handle);

    [DllImport("wac", EntryPoint = "resource_read", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern int raw_resource_read(uint handle, IntPtr out_ptr);

    [DllImport("wac", EntryPoint = "resource_drop", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern int raw_resource_drop(uint handle);

    [DllImport("wac", EntryPoint = "ring_write", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern int raw_ring_write(IntPtr ptr, int len);

    [DllImport("wac", EntryPoint = "ring_read", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern int raw_ring_read(IntPtr out_ptr, int max);

    [DllImport("wac", EntryPoint = "provide", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_provide(
        IntPtr name_ptr, int name_len, IntPtr export_ptr, int export_len);

    [DllImport("wac", EntryPoint = "get", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_get(IntPtr name_ptr, int name_len);

    [DllImport("wac", EntryPoint = "call", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_call(uint service, uint arg);

    [DllImport("wac", EntryPoint = "effect", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_effect(IntPtr export_ptr, int export_len);

    [DllImport("wac", EntryPoint = "on", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern uint raw_on(
        IntPtr event_ptr, int event_len, IntPtr handler_ptr, int handler_len);

    [DllImport("wac", EntryPoint = "emit", CallingConvention = CallingConvention.Cdecl)]
#if WASM
    [WasmImportLinkage]
#endif
    private static extern void raw_emit(IntPtr event_ptr, int event_len, uint arg);

    // --- managed wrappers using (byte[] buffer, int offset, int len) -----
    // Each wrapper pins the buffer for the duration of the call, so the native
    // side sees a stable address. No copying happens at the ABI boundary.

    private sealed class PinnedBuffer : IDisposable
    {
        private readonly GCHandle handle;

        internal IntPtr Ptr { get; }

        internal PinnedBuffer(byte[] buffer, int offset)
        {
            if (buffer is null)
            {
                throw new ArgumentNullException(nameof(buffer));
            }

            if (offset < 0 || offset > buffer.Length)
            {
                throw new ArgumentOutOfRangeException(nameof(offset));
            }

            handle = GCHandle.Alloc(buffer, GCHandleType.Pinned);
            Ptr = buffer.Length == 0
                ? IntPtr.Zero
                : Marshal.UnsafeAddrOfPinnedArrayElement(buffer, offset);
        }

        public void Dispose() => handle.Free();
    }

    internal static void Log(byte[] buffer, int offset, int len)
    {
        using var p = new PinnedBuffer(buffer, offset);
        raw_log(p.Ptr, len);
    }

    internal static uint ResourceNew(byte[] buffer, int offset, int len)
    {
        using var p = new PinnedBuffer(buffer, offset);
        return raw_resource_new(p.Ptr, len);
    }

    internal static int ResourceLen(uint handle) => raw_resource_len(handle);

    internal static int ResourceRead(uint handle, byte[] buffer, int offset)
    {
        using var p = new PinnedBuffer(buffer, offset);
        return raw_resource_read(handle, p.Ptr);
    }

    internal static int ResourceDrop(uint handle) => raw_resource_drop(handle);

    internal static int RingWrite(byte[] buffer, int offset, int len)
    {
        using var p = new PinnedBuffer(buffer, offset);
        return raw_ring_write(p.Ptr, len);
    }

    internal static int RingRead(byte[] buffer, int offset, int max)
    {
        using var p = new PinnedBuffer(buffer, offset);
        return raw_ring_read(p.Ptr, max);
    }

    internal static uint Provide(
        byte[] name, int nameOffset, int nameLen,
        byte[] exportFn, int exportOffset, int exportLen)
    {
        using var n = new PinnedBuffer(name, nameOffset);
        using var e = new PinnedBuffer(exportFn, exportOffset);
        return raw_provide(n.Ptr, nameLen, e.Ptr, exportLen);
    }

    internal static uint Get(byte[] name, int offset, int len)
    {
        using var p = new PinnedBuffer(name, offset);
        return raw_get(p.Ptr, len);
    }

    internal static uint Call(uint service, uint arg) => raw_call(service, arg);

    internal static uint Effect(byte[] exportFn, int offset, int len)
    {
        using var p = new PinnedBuffer(exportFn, offset);
        return raw_effect(p.Ptr, len);
    }

    internal static uint On(
        byte[] eventName, int eventOffset, int eventLen,
        byte[] handler, int handlerOffset, int handlerLen)
    {
        using var e = new PinnedBuffer(eventName, eventOffset);
        using var h = new PinnedBuffer(handler, handlerOffset);
        return raw_on(e.Ptr, eventLen, h.Ptr, handlerLen);
    }

    internal static void Emit(byte[] eventName, int offset, int len, uint arg)
    {
        using var p = new PinnedBuffer(eventName, offset);
        raw_emit(p.Ptr, len, arg);
    }
}
