package io.github.lasertsole.wac.sdk;

/**
 * Injection point for the 13 Flat ABI host functions.
 *
 * <p>The runtime truth source is {@code sdk/ABI.md}: every import lives in
 * module {@code wac}, handles are {@code int} (zero means failure or
 * not-found), and text crosses the boundary as UTF-8 bytes. This interface is
 * the Java-side seam: a TeaVM-WASI or JNI bridge implements it by mapping each
 * method to a {@code wac} import, while native tests replace it with a
 * recorder. Marshalling a {@code byte[]} into linear memory as
 * {@code (byte[], offset, len)} belongs to that bridge, not to this interface.
 */
public final class WacHost {

    /**
     * Java mirror of the {@code wac} Flat ABI imports. All string-like values
     * are UTF-8 encoded {@code byte[]}; all handles are {@code int}.
     */
    public interface Host {
        /** {@code wac.log(ptr, len) -> void} */
        void log(byte[] message);

        /** {@code wac.resource_new(ptr, len) -> i32} */
        int resourceNew(byte[] payload);

        /** {@code wac.resource_len(handle) -> i32} */
        int resourceLen(int handle);

        /** {@code wac.resource_read(handle, out_ptr) -> i32}; writes into {@code out}, returns bytes written. */
        int resourceRead(int handle, byte[] out);

        /** {@code wac.resource_drop(handle) -> i32} */
        int resourceDrop(int handle);

        /** {@code wac.ring_write(ptr, len) -> i32} */
        int ringWrite(byte[] data);

        /** {@code wac.ring_read(out_ptr, max) -> i32}; writes into {@code out}, returns bytes written. */
        int ringRead(byte[] out, int max);

        /** {@code wac.provide(name_ptr, name_len, fn_ptr, fn_len) -> i32} */
        int provide(byte[] name, byte[] exportName);

        /** {@code wac.get(name_ptr, name_len) -> i32} */
        int get(byte[] name);

        /** {@code wac.call(service, arg) -> i32} */
        int call(int service, int arg);

        /** {@code wac.effect(fn_ptr, fn_len) -> i32} */
        int effect(byte[] exportName);

        /** {@code wac.on(event_ptr, event_len, fn_ptr, fn_len) -> i32} */
        int on(byte[] event, byte[] handlerName);

        /** {@code wac.emit(event_ptr, event_len, arg) -> void} */
        void emit(byte[] event, int arg);
    }

    private static volatile Host current;

    private WacHost() {
    }

    /** Install (or replace) the bridge used by {@link Wac}. */
    public static void setHost(Host host) {
        current = host;
    }

    /**
     * Return the installed bridge.
     *
     * @throws IllegalStateException if no bridge has been installed
     */
    public static Host host() {
        Host h = current;
        if (h == null) {
            throw new IllegalStateException(
                    "WacHost has no bridge: install a TeaVM/JNI host or call WacHost.setHost() in tests");
        }
        return h;
    }
}
