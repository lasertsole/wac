# wac JavaScript SDK

## Flat ABI 是当前运行时契约

`wac-host` 实例化的是 core wasm module，不是 Component Model 组件。真正的线格式定义在 `sdk/ABI.md`：宿主通过名为 `wac` 的 import 模块注入 13 个函数，guest 必须导出 `memory`、`apply`、可选的 `dispose`，以及 provider / event handler / cleanup 函数。跨边界只传整数句柄或 UTF-8 字节的 `(ptr, len)`，句柄 `0` 表示失败或服务未就绪。

本 SDK 把 13 个 import 包装成高层 API：

| 高层 API | 对应的 `wac` import |
|---|---|
| `log(msg)` | `log(ptr, len)` |
| `provide(name, exportFn)` | `provide(name_ptr, name_len, export_ptr, export_len)` |
| `get(name)` | `get(name_ptr, name_len)` |
| `call(service, arg)` | `call(service, arg)` |
| `effect(exportFn)` | `effect(export_ptr, export_len)` |
| `on(event, handler)` | `on(event_ptr, event_len, handler_ptr, handler_len)` |
| `emit(event, arg)` | `emit(event_ptr, event_len, arg)` |
| `resourceNew(text)` | `resource_new(ptr, len)` |
| `resourceLen(handle)` | `resource_len(handle)` |
| `resourceRead(handle, outPtr)` | `resource_read(handle, out_ptr)` |
| `resourceDrop(handle)` | `resource_drop(handle)` |
| `ringWrite(data)` | `ring_write(ptr, len)` |
| `ringRead(outPtr, max)` | `ring_read(out_ptr, max)` |

字符串由 `TextEncoder` 编码成 UTF-8 写入 `memory.buffer`，再以 `{ ptr, len }` 传给宿主。句柄均为 number；`resourceRead` 与 `ringRead` 返回实际写入的字节数，数据由宿主写进调用方给出的 `outPtr`。

## 用法

```js
import { createWac } from './src/wac_sdk.mjs';

// instance.imports.wac 就是 `wac` 命名空间对象。
const wac = createWac(instance.imports.wac, instance.exports.memory);

wac.log('插件已启动');                       // UTF-8 (ptr, len)
const svc = wac.provide('tools', 'echo_fn'); // 0 表示注册失败
const arg = wac.resourceNew('中文参数');
const result = wac.call(svc, arg);
wac.resourceDrop(arg);
```

`createWac(hostImports, memory)` 也接受 `{ wac: hostImports }` 形状的对象。它只使用显式传入的 imports，从不读取或修改 `globalThis.wac`。

字符串参数写入的 scratch 区默认从线性内存偏移 `1024` 开始，按 4 字节对齐向后分配，空间不足时自动 `memory.grow()`。在真实 guest 中，生成胶水应为输出缓冲区（例如 `resourceRead` 的 `outPtr`）保留独立区域，避免与 wasm 自身的堆栈混淆。

## 测试

在仓库根目录执行：

```text
node sdk/javascript/test/test.mjs
sdk/javascript/test/run.sh
```

测试用 `WebAssembly.Memory` 与 mock 的 `wac` hostImports，断言 13 个 API 的参数编码（包含中文 UTF-8 字节）、返回值和 `resourceRead` 写入内存。无需安装包，也无需联网；`run.sh` 输出 `PASS` 或 `FAIL`。

## componentize-js / jco 路径

纯 JS 模块不能直接作为 core wasm 导出给 `wac-host`。`examples/provider.mjs` 展示了 `apply` / `dispose` 与 provider 函数、事件处理器和 cleanup 函数的写法：用 componentize-js 或 jco 生成 core wasm 胶水时，把 `createPlugin()` 返回的函数绑定到对应导出；也可在 Node 宿主侧直接调用它做测试。

`sdk/*/generated/` 若存在，是 Component Model（`wit/cordis.wit`）的前向兼容预览，仅用于未来组件化构建，**不是**当前 `wac-host` 的导入 / 导出契约。当前运行时以 `sdk/ABI.md` 的 Flat ABI 为准。
