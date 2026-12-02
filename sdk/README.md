# 多语言 SDK

本目录为所有主流语言提供 wac 插件 SDK。运行时真相源是 [`ABI.md`](ABI.md)；
`wit/cordis.wit` 是 Component Model 目标契约，生成的绑定保存在各语言 `src/generated/`，
当前 core-wasm host 不直接加载它们。

| 语言 | 目录 | 本地真实验证 | 产物 |
|---|---|---|---|
| Rust | [`rust/`](rust/) | 6 单测 + wasm 构建 + `wac run` 跨插件互调 | `wasm32-unknown-unknown` core wasm |
| C | [`c/`](c/) | gcc mock host 断言 | core wasm（需 wasi-sdk/clang） |
| C++ | [`cpp/`](cpp/) | g++ mock host 断言 | core wasm（需 wasi-sdk/clang++） |
| Go | [`go/`](go/) | `go test` + `GOOS=wasip1 GOARCH=wasm` 构建 | core wasm |
| Python | [`python/`](python/) | 11 unittest | Python API + componentize-py 路径 |
| Java | [`java/`](java/) | `javac` + `WacTest` | TeaVM-WASI / JNI 桥 |
| C# | [`csharp/`](csharp/) | gcc mock `libwac.so` + `dotnet run` | NativeAOT-wasm 桥（实验） |
| JS / TS | [`javascript/`](javascript/) | node mock import object 断言 | jco / componentize-js 路径 |

统一入口：

```bash
bash scripts/test-sdks.sh all
```

工具链缺失的语言脚本会输出 `SKIP` 并以 0 退出；CI 矩阵会安装工具链并执行同一脚本。
静态契约检查 `scripts/check-sdk-contract.py` 会确认每个 SDK 都包含 13 个 Flat ABI 符号。
