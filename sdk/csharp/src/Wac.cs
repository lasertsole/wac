// High-level C# API over the Flat ABI. Every string is encoded as UTF-8 and
// forwarded as (byte[] buffer, offset, len); every handle is uint and 0 means
// failure or "not ready". This class is a thin, allocation-only wrapper: it
// does not depend on WASI, files, or the Component Model bindings.

using System;
using System.Text;

namespace WacSdk;

public static class Wac
{
    private static byte[] Utf8(string value)
    {
        if (value is null)
        {
            throw new ArgumentNullException(nameof(value));
        }

        return Encoding.UTF8.GetBytes(value);
    }

    // --- diagnostics ----------------------------------------------------

    public static void Log(string message) => Log(Utf8(message), 0, Encoding.UTF8.GetByteCount(message));

    public static void Log(byte[] buffer, int offset, int len) =>
        NativeMethods.Log(buffer, offset, len);

    // --- zero-copy resources --------------------------------------------

    public static uint ResourceNew(string payload)
    {
        byte[] bytes = Utf8(payload);
        return ResourceNew(bytes, 0, bytes.Length);
    }

    public static uint ResourceNew(byte[] buffer, int offset, int len) =>
        NativeMethods.ResourceNew(buffer, offset, len);

    public static int ResourceLen(uint handle) => NativeMethods.ResourceLen(handle);

    // The host writes the whole payload into out_ptr, so buffer must have
    // enough room from offset onward. No length is passed across the ABI.
    public static int ResourceRead(uint handle, byte[] buffer, int offset) =>
        NativeMethods.ResourceRead(handle, buffer, offset);

    public static int ResourceRead(uint handle, byte[] buffer) =>
        ResourceRead(handle, buffer, 0);

    public static int ResourceDrop(uint handle) => NativeMethods.ResourceDrop(handle);

    // --- shared ring -----------------------------------------------------

    public static int RingWrite(string data)
    {
        byte[] bytes = Utf8(data);
        return RingWrite(bytes, 0, bytes.Length);
    }

    public static int RingWrite(byte[] buffer, int offset, int len) =>
        NativeMethods.RingWrite(buffer, offset, len);

    public static int RingRead(byte[] buffer, int offset, int max) =>
        NativeMethods.RingRead(buffer, offset, max);

    public static int RingRead(byte[] buffer, int max) => RingRead(buffer, 0, max);

    // --- services and events --------------------------------------------

    // Returns a service handle (0 if duplicate/failed).
    public static uint Provide(string name, string exportFn) =>
        Provide(Utf8(name), 0, Encoding.UTF8.GetByteCount(name),
                Utf8(exportFn), 0, Encoding.UTF8.GetByteCount(exportFn));

    public static uint Provide(
        byte[] name, int nameOffset, int nameLen,
        byte[] exportFn, int exportOffset, int exportLen) =>
        NativeMethods.Provide(name, nameOffset, nameLen, exportFn, exportOffset, exportLen);

    // Returns 0 when the service is not ready.
    public static uint Get(string name)
    {
        byte[] bytes = Utf8(name);
        return Get(bytes, 0, bytes.Length);
    }

    public static uint Get(byte[] name, int offset, int len) =>
        NativeMethods.Get(name, offset, len);

    public static uint Call(uint service, uint arg) => NativeMethods.Call(service, arg);

    // The host currently returns 0 for effect/on; treat these as raw status
    // values, not as handles.
    public static uint Effect(string exportFn)
    {
        byte[] bytes = Utf8(exportFn);
        return Effect(bytes, 0, bytes.Length);
    }

    public static uint Effect(byte[] exportFn, int offset, int len) =>
        NativeMethods.Effect(exportFn, offset, len);

    public static uint On(string eventName, string handlerFn) =>
        On(Utf8(eventName), 0, Encoding.UTF8.GetByteCount(eventName),
           Utf8(handlerFn), 0, Encoding.UTF8.GetByteCount(handlerFn));

    public static uint On(
        byte[] eventName, int eventOffset, int eventLen,
        byte[] handlerFn, int handlerOffset, int handlerLen) =>
        NativeMethods.On(eventName, eventOffset, eventLen, handlerFn, handlerOffset, handlerLen);

    public static void Emit(string eventName, uint arg)
    {
        byte[] bytes = Utf8(eventName);
        Emit(bytes, 0, bytes.Length, arg);
    }

    public static void Emit(byte[] eventName, int offset, int len, uint arg) =>
        NativeMethods.Emit(eventName, offset, len, arg);
}
