package io.github.lasertsole.wac.sdk;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Objects;

/**
 * High-level Cordis-style API on top of the Flat ABI {@link WacHost.Host}.
 *
 * <p>Handles are {@code int} and {@code 0} means failure/not-found. Strings are
 * encoded as UTF-8 here; the bridge installed in {@link WacHost} turns those
 * bytes into the {@code (ptr, len)} pairs of the {@code wac} imports.
 */
public final class Wac {

    private Wac() {
    }

    /** {@code ctx.logger.info(message)} */
    public static void log(String message) {
        WacHost.host().log(utf8(message));
    }

    /** Wrap UTF-8 bytes in a host resource handle. */
    public static int resourceNew(byte[] payload) {
        return WacHost.host().resourceNew(payload);
    }

    /** Convenience overload for textual payloads. */
    public static int resourceNew(String text) {
        return resourceNew(utf8(text));
    }

    /** Byte length of the payload behind {@code handle}. */
    public static int resourceLen(int handle) {
        return WacHost.host().resourceLen(handle);
    }

    /** Copy the payload into {@code out}; returns the number of bytes written. */
    public static int resourceRead(int handle, byte[] out) {
        return WacHost.host().resourceRead(handle, out);
    }

    /** Read the whole payload into a freshly allocated array. */
    public static byte[] resourceRead(int handle) {
        byte[] out = new byte[Math.max(resourceLen(handle), 0)];
        return fit(out, resourceRead(handle, out));
    }

    /** Release a resource handle. */
    public static int resourceDrop(int handle) {
        return WacHost.host().resourceDrop(handle);
    }

    /** Write bytes to the shared ring; returns the number of bytes written. */
    public static int ringWrite(byte[] data) {
        return WacHost.host().ringWrite(data);
    }

    /** Read at most {@code max} bytes from the shared ring into {@code out}. */
    public static int ringRead(byte[] out, int max) {
        return WacHost.host().ringRead(out, max);
    }

    /** Read at most {@code max} bytes from the shared ring into a new array. */
    public static byte[] ringRead(int max) {
        if (max < 0) {
            throw new IllegalArgumentException("max must be >= 0");
        }
        byte[] out = new byte[max];
        return fit(out, ringRead(out, max));
    }

    /** {@code ctx.provide(name, impl)}: register an exported function as a service. */
    public static int provide(String name, String exportFn) {
        return WacHost.host().provide(utf8(name), utf8(exportFn));
    }

    /** {@code ctx.<service>}: resolve a service handle, or {@code 0} if not ready. */
    public static int get(String name) {
        return WacHost.host().get(utf8(name));
    }

    /** Call a provider's exported function with an argument handle. */
    public static int call(int service, int arg) {
        return WacHost.host().call(service, arg);
    }

    /** Register a cleanup export, unwound by the host on unload. */
    public static int effect(String exportFn) {
        return WacHost.host().effect(utf8(exportFn));
    }

    /** Register an event handler export. */
    public static int on(String event, String handlerFn) {
        return WacHost.host().on(utf8(event), utf8(handlerFn));
    }

    /** Emit an event with a payload handle. */
    public static void emit(String event, int arg) {
        WacHost.host().emit(utf8(event), arg);
    }

    private static byte[] utf8(String value) {
        return Objects.requireNonNull(value, "string").getBytes(StandardCharsets.UTF_8);
    }

    private static byte[] fit(byte[] buffer, int written) {
        if (written <= 0) {
            return new byte[0];
        }
        return written >= buffer.length ? buffer : Arrays.copyOf(buffer, written);
    }
}
