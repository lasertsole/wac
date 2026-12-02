// Native console test: no xunit, no network restore. libwac.so is built by
// test/run.sh from tests/Native/wac_mock.c and loaded through the same
// DllImport("wac") path that the SDK uses in production.

using System;
using System.Runtime.InteropServices;
using System.Text;
using WacSdk;

internal static class MockApi
{
    [DllImport("wac", EntryPoint = "mock_reset", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void Reset();

    [DllImport("wac", EntryPoint = "mock_count", CallingConvention = CallingConvention.Cdecl)]
    internal static extern int Count();

    [DllImport("wac", EntryPoint = "mock_fn", CallingConvention = CallingConvention.Cdecl)]
    internal static extern IntPtr FnPtr(int i);

    [DllImport("wac", EntryPoint = "mock_a_len", CallingConvention = CallingConvention.Cdecl)]
    internal static extern int ALen(int i);

    [DllImport("wac", EntryPoint = "mock_a", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void A(int i, IntPtr outBuf);

    [DllImport("wac", EntryPoint = "mock_b_len", CallingConvention = CallingConvention.Cdecl)]
    internal static extern int BLen(int i);

    [DllImport("wac", EntryPoint = "mock_b", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void B(int i, IntPtr outBuf);

    [DllImport("wac", EntryPoint = "mock_h1", CallingConvention = CallingConvention.Cdecl)]
    internal static extern uint H1(int i);

    [DllImport("wac", EntryPoint = "mock_h2", CallingConvention = CallingConvention.Cdecl)]
    internal static extern uint H2(int i);

    [DllImport("wac", EntryPoint = "mock_set_get", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void SetGet(uint handle);

    [DllImport("wac", EntryPoint = "mock_set_call", CallingConvention = CallingConvention.Cdecl)]
    internal static extern void SetCall(uint result);
}

internal static class Program
{
    private static int failures;

    private static void Check(bool ok, string label)
    {
        if (ok)
        {
            Console.WriteLine("PASS: " + label);
        }
        else
        {
            failures++;
            Console.WriteLine("FAIL: " + label);
        }
    }

    private static void CheckBytes(byte[] actual, byte[] expected, string label)
    {
        bool ok = actual.Length == expected.Length;
        if (ok)
        {
            for (int i = 0; i < actual.Length; i++)
            {
                if (actual[i] != expected[i])
                {
                    ok = false;
                    break;
                }
            }
        }

        Check(ok, label + " (expected " + expected.Length + " bytes)");
    }

    private static string Fn(int i) => Marshal.PtrToStringUTF8(MockApi.FnPtr(i)) ?? string.Empty;

    private static byte[] ReadBytes(int i, int len, Action<int, IntPtr> copy)
    {
        var buf = new byte[len];
        if (len == 0)
        {
            return buf;
        }

        var handle = GCHandle.Alloc(buf, GCHandleType.Pinned);
        try
        {
            copy(i, handle.AddrOfPinnedObject());
        }
        finally
        {
            handle.Free();
        }

        return buf;
    }

    private static byte[] A(int i) => ReadBytes(i, MockApi.ALen(i), MockApi.A);

    private static byte[] B(int i) => ReadBytes(i, MockApi.BLen(i), MockApi.B);

    private static byte[] Slice(byte[] src, int offset, int len) =>
        new ArraySegment<byte>(src, offset, len).ToArray();

    private static void TestLog()
    {
        MockApi.Reset();
        Wac.Log("hello");
        Check(MockApi.Count() == 1, "log: exactly one import call");
        Check(Fn(0) == "log", "log: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("hello"), "log: UTF-8 bytes and length");

        MockApi.Reset();
        byte[] padded = { 9, 9, (byte)'a', (byte)'b', (byte)'c', 9 };
        Wac.Log(padded, 2, 3);
        CheckBytes(A(0), Encoding.UTF8.GetBytes("abc"), "log: honours buffer offset");

        MockApi.Reset();
        Wac.Log("你好");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("你好"), "log: multi-byte UTF-8 encoding");
    }

    private static void TestResources()
    {
        MockApi.Reset();
        uint h = Wac.ResourceNew("payload");
        Check(h != 0, "resource_new: nonzero handle");
        Check(Fn(0) == "resource_new", "resource_new: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("payload"), "resource_new: UTF-8 payload");

        Check(Wac.ResourceLen(h) == 7, "resource_len: payload byte length");
        Check(MockApi.H1(1) == h, "resource_len: handle forwarded");

        byte[] buf = new byte[16];
        Array.Fill(buf, (byte)0xCC);
        int n = Wac.ResourceRead(h, buf, 3);
        Check(n == 7, "resource_read: returns written length");
        Check(MockApi.H1(2) == h, "resource_read: handle forwarded");
        Check(buf[0] == 0xCC && buf[1] == 0xCC && buf[2] == 0xCC,
            "resource_read: bytes before offset untouched");
        CheckBytes(Slice(buf, 3, 7), Encoding.UTF8.GetBytes("payload"),
            "resource_read: payload written at offset");

        Check(Wac.ResourceDrop(h) == 1, "resource_drop: success");
        Check(Wac.ResourceDrop(h) == 0, "resource_drop: second drop fails");

        MockApi.Reset();
        byte[] padded = { 0, (byte)'x', (byte)'y', (byte)'z', 0 };
        uint h2 = Wac.ResourceNew(padded, 1, 3);
        Check(Wac.ResourceLen(h2) == 3, "resource_new: byte[] offset/len overload");
    }

    private static void TestRing()
    {
        MockApi.Reset();
        int written = Wac.RingWrite("ring-data");
        Check(written == 9, "ring_write: returns byte count");
        Check(Fn(0) == "ring_write", "ring_write: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("ring-data"), "ring_write: UTF-8 payload");

        byte[] buf = new byte[32];
        int read = Wac.RingRead(buf, 4, 32);
        Check(read == 9, "ring_read: returns byte count");
        Check(Fn(1) == "ring_read", "ring_read: import name");
        Check(MockApi.H1(1) == 32, "ring_read: max forwarded");
        CheckBytes(Slice(buf, 4, 9), Encoding.UTF8.GetBytes("ring-data"),
            "ring_read: payload written at offset");

        byte[] small = new byte[4];
        Check(Wac.RingRead(small, 0, small.Length) == 4, "ring_read: honours max");
    }

    private static void TestProvide()
    {
        MockApi.Reset();
        uint svc = Wac.Provide("echo", "EchoFn");
        Check(svc != 0, "provide: nonzero service handle");
        Check(Fn(0) == "provide", "provide: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("echo"), "provide: name bytes");
        CheckBytes(B(0), Encoding.UTF8.GetBytes("EchoFn"), "provide: export name bytes");

        MockApi.Reset();
        byte[] nb = { 0, (byte)'e', (byte)'c', (byte)'h', (byte)'o', 0 };
        byte[] fb = { 0, (byte)'F', (byte)'n', 0 };
        Wac.Provide(nb, 1, 4, fb, 1, 2);
        CheckBytes(A(0), Encoding.UTF8.GetBytes("echo"), "provide: name offset");
        CheckBytes(B(0), Encoding.UTF8.GetBytes("Fn"), "provide: export offset");
    }

    private static void TestGet()
    {
        MockApi.Reset();
        MockApi.SetGet(4242);
        uint svc = Wac.Get("echo");
        Check(svc == 4242, "get: returns service handle");
        Check(Fn(0) == "get", "get: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("echo"), "get: name bytes");
    }

    private static void TestCall()
    {
        MockApi.Reset();
        MockApi.SetCall(777);
        uint result = Wac.Call(11, 22);
        Check(result == 777, "call: returns result handle");
        Check(Fn(0) == "call", "call: import name");
        Check(MockApi.H1(0) == 11 && MockApi.H2(0) == 22, "call: both handles forwarded");
    }

    private static void TestEffect()
    {
        MockApi.Reset();
        uint status = Wac.Effect("cleanup");
        Check(status == 0, "effect: host success status is 0");
        Check(Fn(0) == "effect", "effect: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("cleanup"), "effect: export name bytes");
    }

    private static void TestOn()
    {
        MockApi.Reset();
        uint status = Wac.On("turn", "Handler");
        Check(status == 0, "on: host success status is 0");
        Check(Fn(0) == "on", "on: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("turn"), "on: event name bytes");
        CheckBytes(B(0), Encoding.UTF8.GetBytes("Handler"), "on: handler export bytes");
    }

    private static void TestEmit()
    {
        MockApi.Reset();
        Wac.Emit("turn", 55);
        Check(MockApi.Count() == 1, "emit: exactly one import call");
        Check(Fn(0) == "emit", "emit: import name");
        CheckBytes(A(0), Encoding.UTF8.GetBytes("turn"), "emit: event name bytes");
        Check(MockApi.H1(0) == 55, "emit: argument handle forwarded");
    }

    private static int Main()
    {
        TestLog();
        TestResources();
        TestRing();
        TestProvide();
        TestGet();
        TestCall();
        TestEffect();
        TestOn();
        TestEmit();

        if (failures != 0)
        {
            Console.WriteLine("FAILED: " + failures + " assertion(s)");
            return 1;
        }

        Console.WriteLine("ALL WAC SDK TESTS PASSED");
        return 0;
    }
}
