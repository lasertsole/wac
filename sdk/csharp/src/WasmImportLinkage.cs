// NativeAOT-wasm needs [WasmImportLinkage] on custom wasm imports. The
// attribute ships with .NET 9; this stand-in keeps the WASM build compiling
// on net8.0. It lives in its own file because C# cannot mix a block-scoped
// namespace with a file-scoped one in the same source file.
#if WASM && !NET9_0_OR_GREATER
using System;

namespace System.Runtime.InteropServices
{
    [AttributeUsage(AttributeTargets.Method, Inherited = false)]
    internal sealed class WasmImportLinkageAttribute : Attribute
    {
    }
}
#endif
