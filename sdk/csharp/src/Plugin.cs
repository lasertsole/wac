// Plugin shape for the current core-wasm runtime. The host calls the exported
// `apply` and `dispose` functions, both with signature () -> i32; a 0 status
// means success. In a NativeAOT-wasm build these overrides would be invoked
// from [UnmanagedCallersOnly] exports named `apply` and `dispose`. Exports and
// wasm linking are not wired up by this class - see README.md for the status
// of the experimental wasm path.

using System;
using System.Collections.Generic;

namespace WacSdk;

public abstract class Plugin
{
    public abstract int Apply();

    public abstract int Dispose();
}

// Mirrors the WIT record `metadata { name, inject, isolate }` in
// wit/cordis.wit (Component Model preview). The current host does NOT call a
// runtime `meta` export: the PluginSpec (name/inject/isolate) is built from
// the manifest by wac-cli before the module is instantiated. This type is
// provided for parity with the WIT contract and future component builds.
public sealed class PluginMeta
{
    public PluginMeta(string name, IReadOnlyList<string> inject, string isolate)
    {
        Name = name ?? throw new ArgumentNullException(nameof(name));
        Inject = inject ?? throw new ArgumentNullException(nameof(inject));
        Isolate = isolate ?? throw new ArgumentNullException(nameof(isolate));
    }

    public string Name { get; }

    public IReadOnlyList<string> Inject { get; }

    // Empty string means the global isolate.
    public string Isolate { get; }
}
