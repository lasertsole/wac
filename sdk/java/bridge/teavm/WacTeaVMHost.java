package io.github.lasertsole.wac.sdk.bridge.teavm;

import io.github.lasertsole.wac.sdk.WacHost;
import org.teavm.interop.Import;

/**
 * EXPERIMENTAL TeaVM-WASI bridge skeleton. Not compiled by {@code test/run.sh}.
 *
 * <p>The {@code @Import(module = "wac", name = "...")} declarations mirror the
 * 13 imports of {@code sdk/ABI.md}. The exact TeaVM interop API and the
 * {@code byte[]} to linear-memory {@code (ptr, len)} marshalling are
 * runtime-version specific and are intentionally left unimplemented here.
 * Do not use this skeleton as evidence of an end-to-end working path.
 */
public final class WacTeaVMHost implements WacHost.Host {

    @Import(module = "wac", name = "log")
    private static native void logNative(int ptr, int len);

    @Import(module = "wac", name = "resource_new")
    private static native int resourceNewNative(int ptr, int len);

    @Import(module = "wac", name = "resource_len")
    private static native int resourceLenNative(int handle);

    @Import(module = "wac", name = "resource_read")
    private static native int resourceReadNative(int handle, int outPtr);

    @Import(module = "wac", name = "resource_drop")
    private static native int resourceDropNative(int handle);

    @Import(module = "wac", name = "ring_write")
    private static native int ringWriteNative(int ptr, int len);

    @Import(module = "wac", name = "ring_read")
    private static native int ringReadNative(int outPtr, int max);

    @Import(module = "wac", name = "provide")
    private static native int provideNative(
            int namePtr, int nameLen, int exportPtr, int exportLen);

    @Import(module = "wac", name = "get")
    private static native int getNative(int namePtr, int nameLen);

    @Import(module = "wac", name = "call")
    private static native int callNative(int service, int arg);

    @Import(module = "wac", name = "effect")
    private static native int effectNative(int exportPtr, int exportLen);

    @Import(module = "wac", name = "on")
    private static native int onNative(
            int eventPtr, int eventLen, int handlerPtr, int handlerLen);

    @Import(module = "wac", name = "emit")
    private static native void emitNative(int eventPtr, int eventLen, int arg);

    @Override
    public void log(byte[] message) {
        throw unsupported("log");
    }

    @Override
    public int resourceNew(byte[] payload) {
        throw unsupported("resource_new");
    }

    @Override
    public int resourceLen(int handle) {
        throw unsupported("resource_len");
    }

    @Override
    public int resourceRead(int handle, byte[] out) {
        throw unsupported("resource_read");
    }

    @Override
    public int resourceDrop(int handle) {
        throw unsupported("resource_drop");
    }

    @Override
    public int ringWrite(byte[] data) {
        throw unsupported("ring_write");
    }

    @Override
    public int ringRead(byte[] out, int max) {
        throw unsupported("ring_read");
    }

    @Override
    public int provide(byte[] name, byte[] exportName) {
        throw unsupported("provide");
    }

    @Override
    public int get(byte[] name) {
        throw unsupported("get");
    }

    @Override
    public int call(int service, int arg) {
        throw unsupported("call");
    }

    @Override
    public int effect(byte[] exportName) {
        throw unsupported("effect");
    }

    @Override
    public int on(byte[] event, byte[] handlerName) {
        throw unsupported("on");
    }

    @Override
    public void emit(byte[] event, int arg) {
        throw unsupported("emit");
    }

    private static UnsupportedOperationException unsupported(String name) {
        return new UnsupportedOperationException(
                "EXPERIMENTAL TeaVM bridge: " + name + " needs (ptr, len) marshalling");
    }
}
