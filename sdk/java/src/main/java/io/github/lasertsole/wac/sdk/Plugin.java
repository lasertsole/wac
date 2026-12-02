package io.github.lasertsole.wac.sdk;

import java.util.Arrays;

/**
 * Optional base class for Java plugins.
 *
 * <p>The live host takes the plugin spec (name / inject / isolate) from the
 * manifest, not from this class. {@link #meta()} is an optional static
 * declaration that mirrors the WIT {@code plugin} interface
 * ({@code wit/cordis.wit}: {@code record metadata { name, inject, isolate }});
 * the current {@code wac-host} does not read it. A bridge may choose to expose
 * it at build time for dependency topology, but it is not a runtime contract.
 *
 * <p>Lifecycle methods return {@code 0} on success, matching the Flat ABI
 * exports {@code apply() -> i32} and {@code dispose() -> i32}.
 */
public abstract class Plugin {

    /** Static plugin declaration aligned with WIT {@code record metadata}. */
    public static final class PluginMeta {
        /** Plugin name. */
        public final String name;
        /** Capability names injected by the host. */
        public final String[] inject;
        /** Isolation group; WIT declares this as {@code string}, not a boolean. */
        public final String isolate;

        public PluginMeta(String name, String[] inject, String isolate) {
            this.name = name;
            this.inject = inject == null ? new String[0] : inject.clone();
            this.isolate = isolate;
        }

        @Override
        public String toString() {
            return "PluginMeta(name=" + name + ", inject=" + Arrays.toString(inject)
                    + ", isolate=" + isolate + ")";
        }
    }

    /** Called once injected services are ready; return {@code 0} for success. */
    public abstract int apply();

    /** Called on unload; return {@code 0} for success. */
    public abstract int dispose();

    /** Optional static declaration; override to mirror the plugin's WIT metadata. */
    public PluginMeta meta() {
        return new PluginMeta(getClass().getSimpleName(), new String[0], "");
    }
}
