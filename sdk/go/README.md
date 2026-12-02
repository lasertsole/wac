# wac Go SDK

这是当前运行时的 Go SDK。`sdk/ABI.md` 是 Flat ABI 的真相源：宿主通过 wasmtime linker 把 13 个导入函数注入到模块名 `"wac"` 下，跨边界只传 `i32/u32`，字符串以 UTF-8 字节的 `(ptr, len)` 表示，句柄为 `uint32`，`0` 表示失败或未找到。

当前 `wac-host` 实例化的是 **core wasm module**，不会直接加载 component。`src/generated/`（若存在）保存的是 Component Model 预览绑定，面向未来目标契约，不是当前 host 的契约，请不要用它来对接现有运行时。

## 目录

- `go.mod`：module `github.com/lasertsole/wac/sdk/go`，Go 1.22。
- `wac/abi_wasm.go`：build tag `wasm`，13 个 `//go:wasmimport wac <name>` 声明。
- `wac/abi_mock.go`：build tag `!wasm`，native 测试用的可覆盖 mock。
- `wac/sdk.go`：高层 API。
- `wac/sdk_test.go`：native 单元测试。
- `examples/provider/main.go`：示例插件，注册 `echo` 服务。
- `test/run.sh`：一键检测并运行测试与 wasm 构建检查。

## Flat ABI 导入

| 导入名 | 签名 |
|---|---|
| `log` | `(ptr, len) -> void` |
| `resource_new` | `(ptr, len) -> i32` |
| `resource_len` | `(handle) -> i32` |
| `resource_read` | `(handle, out_ptr) -> i32` |
| `resource_drop` | `(handle) -> i32` |
| `ring_write` | `(ptr, len) -> i32` |
| `ring_read` | `(out_ptr, max) -> i32` |
| `provide` | `(name_ptr, name_len, export_ptr, export_len) -> i32` |
| `get` | `(name_ptr, name_len) -> i32` |
| `call` | `(service, arg) -> i32` |
| `effect` | `(export_ptr, export_len) -> i32` |
| `on` | `(event_ptr, event_len, handler_ptr, handler_len) -> i32` |
| `emit` | `(event_ptr, event_len, arg) -> void` |

Go 1.22 的 `//go:wasmimport` 不允许 `uintptr` 参数（Go 1.24 起才允许），因此 `abi_wasm.go` 用 `unsafe.Pointer` 表示 `ptr`，用 `uint32` 表示 `len` 与所有句柄，生成的仍是 ABI.md 定义的 `i32` 线格式。高层 API 不依赖 `syscall` 或文件系统，wasm 与 native 路径共用同一份 `sdk.go`。

## 高层 API

`Log`, `ResourceNew`, `ResourceLen`, `ResourceRead`, `ResourceDrop`, `Provide`, `Get`, `Call`, `Effect`, `On`, `Emit`, `RingWrite`, `RingRead`。

字符串参数使用 `string` 或 `[]byte`，按 UTF-8 编码后传给宿主；句柄一律为 `uint32`。例如：

```go
wac.Log("hello")
h := wac.Provide("echo", "echoFn")
svc := wac.Get("echo")
result := wac.Call(svc, wac.ResourceNew([]byte("ping")))
wac.Emit("turn", result)
```

## Native 测试

本机没有 Go 工具链时，`test/run.sh` 会输出 `SKIP go not found` 并以 0 退出。安装了 Go 的环境（例如 GitHub Actions 的 setup-go）可以直接运行：

```sh
cd sdk/go
./test/run.sh
```

脚本会执行 `go test ./...`，并尝试 `GOOS=wasip1 GOARCH=wasm go build ./examples/provider` 验证 wasm 路径可编译。也可以单独运行 `go test ./...`：native 构建自动选中 `abi_mock.go`，测试通过全局的 `wac.Hooks`、`wac.Results` 与 `wac.Calls` 断言每个导入收到的参数字节和返回值。

## 构建 wasm 插件

当前 host 需要导出 `memory`、`apply`、可选的 `dispose`，以及由 `provide`/`on`/`effect` 注册的函数。Go 工具链需要能生成这些导出：

```sh
# Go 1.24+ 的 reactor 库；把示例中的 //export 标记换成 //go:wasmexport
GOOS=wasip1 GOARCH=wasm go build -buildmode=c-shared -o provider.wasm ./examples/provider

# TinyGo 沿用例子的 //export 标记
tinygo build -target=wasi -o provider.wasm ./examples/provider
```

仅做编译检查（不要求生成导出）时可用：

```sh
GOOS=wasip1 GOARCH=wasm go build ./examples/provider
```

`//export` 对 Go 编译器而言只是注释，所以上面的编译检查在 Go 1.22 及以上都可以通过。要得到可被 host 实例化的模块，请使用带导出支持的构建方式。
