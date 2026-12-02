// Example plugin following the current core-wasm plugin shape. The host calls
// the `apply` / `dispose` exports; in a NativeAOT-wasm build these overrides
// would be invoked from [UnmanagedCallersOnly] wrappers named apply/dispose.

using WacSdk;

namespace WacSdk.Examples;

public sealed class ProviderPlugin : Plugin
{
    public override int Apply()
    {
        uint service = Wac.Provide("echo", "EchoFn");
        Wac.Log(service == 0 ? "provide echo failed" : "echo service ready");
        return service == 0 ? 1 : 0;
    }

    public override int Dispose() => 0;
}
