# wac C# SDK（Flat ABI）

当前 `wac-host` 实例化的是 **core wasm module**。真正被 wasmtime linker 注入、
被 `wac.call` 跨插件桥接的线格式是 `sdk/ABI.md` 定义的 **Flat ABI**，本 SDK
以它为真相源，而不是以 `wit/cordis.wit` 的 Component Model 契约为准。

## 目录

| 路径 | 作用 |
| --- | --- |
| `Wac.Sdk.csproj` | net8.0 类库；只编译 `src/**/*.cs`，排除 `src/generated/` |
| `src/NativeMethods.cs` | 13 个 `[DllImport("wac", EntryPoint = "...")]` 导入声明，以及 `(byte[], offset, len)` 固定缓冲的转发层 |
| `src/Wac.cs` | 高层 API：`Log`、`ResourceNew`、`ResourceLen`、`ResourceRead`、`ResourceDrop`、`RingWrite`、`RingRead`、`Provide`、`Get`、`Call`、`Effect`、`On`、`Emit` |
| `src/Plugin.cs` | `Plugin` 抽象基类与对齐 WIT 的 `PluginMeta` |
| `tests/Wac.Sdk.Tests.csproj` | net8.0 console 测试，不依赖 xunit，引用本类库 |
| `tests/Program.cs` | 断言每个高层 API 的参数编码、偏移和返回值 |
| `tests/Native/wac_mock.c` | 用 gcc 编译成 `libwac.so` 的 native mock，实现 13 个导入符号 |
| `test/run.sh` | 一键检测工具链并运行 native 测试 |
| `examples/ProviderPlugin.cs` | 示例插件，在 `Apply()` 中调用 `Wac.Provide("echo", "EchoFn")` |
| `src/generated/` | wit-bindgen 产出的 Component Model 预览绑定，保留但不参与编译 |

## Flat ABI 要点

- 导入模块名必须是 `wac`。所有字符串以 UTF-8 字节的 `(ptr, len)` 传递；跨边界只传
  `i32/u32` 句柄或长度，大对象不复制进宿主。
- 句柄是 `uint`，`0` 表示失败、未找到或尚未就绪。注意 `effect` 和 `on` 在当前宿主中
  总是返回 `0` 表示成功，它们不是句柄。
- 插件需要导出 `memory` 与 `apply`，可选导出 `dispose`、provider 函数、事件处理器和
  cleanup；`apply`/`dispose` 的签名是 `() -> i32`。
- `src/NativeMethods.cs` 用 `byte[] buffer, int offset, int len` 包装字符串参数，
  通过 `GCHandle` 固定数组后把正确的地址和长度传给宿主，因此偏移是真实的字节偏移。
- 当前宿主的插件 spec（name/inject/isolate）来自 manifest，`PluginMeta` 只是与 WIT
  的 `metadata` 记录保持形状一致，并不会被运行时调用。

## native mock 测试

本机：

```sh
sh sdk/csharp/test/run.sh
```

脚本先检测 `dotnet` 与 `gcc`，缺失任一就输出 `SKIP ... not found` 并以 0 退出。
工具链齐全时，它会执行：

```sh
gcc -shared -fPIC -o tests/Native/libwac.so tests/Native/wac_mock.c
LD_LIBRARY_PATH="$PWD/tests/Native" dotnet run --project tests
```

测试进程通过同一套 `DllImport("wac")` 加载 `libwac.so`，逐项打印 `PASS`，全部通过
输出 `ALL WAC SDK TESTS PASSED`；断言失败则返回非零。GitHub Actions 的 setup-dotnet
提供 dotnet 8，因此 CI 会真实执行这套测试，本机缺少 dotnet 时只会 SKIP。

## 关于 `src/generated/`

该目录保存由 `wit/cordis.wit` 生成的 **Component Model 预览绑定**，面向未来的组件化
构建路径。当前 `wac-host` 加载的是 core wasm 模块，**不会**直接加载这些绑定产出的
组件，所以它们从 `Wac.Sdk.csproj` 的编译项中被排除，文件本身保持原样。

## wasm 路径状态

若要把本 SDK 用于 wasm，需要 NativeAOT-wasm 工具链，并且要解决自定义导入模块名的
桥接问题：`WasmImportLinkage` 在 .NET 9 起才可用，本 SDK 只在 `WASM` 符号下添加该
属性，以便 linker 使用 `wac` 作为 wasm import 的 module 名。此外还需要在目标工程里
提供 `apply`/`dispose` 导出以及由 `provide`/`on`/`effect` 注册的函数导出。

这条路径目前是 **实验性** 的：本仓库尚未提供完整的 NativeAOT-wasm 构建脚本或自定义
导入桥，也没有对本 SDK 做 wasm 端到端验证。已经验证的是上面的 native mock 路径。
