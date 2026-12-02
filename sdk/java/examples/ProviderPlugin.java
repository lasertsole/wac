package io.github.lasertsole.wac.sdk.examples;

import io.github.lasertsole.wac.sdk.Plugin;
import io.github.lasertsole.wac.sdk.Wac;

/**
 * Minimal provider plugin: registers an exported function as the "echo" service.
 *
 * <p>Only the Java-side logic is shown here. A real wasm build needs a bridge
 * that exports {@code apply}, {@code dispose}, {@code memory} and the function
 * registered below under the name {@code echoFn}.
 */
public final class ProviderPlugin extends Plugin {

    @Override
    public int apply() {
        return Wac.provide("echo", "echoFn");
    }

    @Override
    public int dispose() {
        return 0;
    }

    @Override
    public PluginMeta meta() {
        return new PluginMeta("provider", new String[0], "");
    }

    /** Provider export: {@code (arg_handle: i32) -> i32}. */
    public static int echoFn(int argHandle) {
        return argHandle;
    }
}
