# wac Python SDK

## Flat ABI 是当前运行时契约

`wac-host` 实例化的是 **core wasm module**，不是 Component Model 组件。真正的线格式定义在 `sdk/ABI.md`：宿主通过唯一模块名 `wac` 注入 13 个函数，guest 必须导出 `memory`、`apply`、可选的 `dispose`，以及 provider / event handler / cleanup 函数。跨边界只传整数句柄或 UTF-8 字节的 `(ptr, len)`，句柄 `0` 表示失败或服务未就绪。

本 SDK 把 13 个 import 包装成高层 API：

| 高层 API | 对应的 `wac` import |
|---|---|
| `log(message)` | `log(ptr, len)` |
| `provide(name, export_fn)` | `provide(name_ptr, name_len, export_ptr, export_len)` |
| `get(name)` | `get(name_ptr, name_len)` |
| `call(service, arg)` | `call(service, arg)` |
| `effect(export_fn)` | `effect(export_ptr, export_len)` |
| `on(event, handler)` | `on(event_ptr, event_len, handler_ptr, handler_len)` |
| `emit(event, arg)` | `emit(event_ptr, event_len, arg)` |
| `resource_new(data)` | `resource_new(ptr, len)` |
| `resource_len(handle)` | `resource_len(handle)` |
| `resource_read(handle, out_ptr)` | `resource_read(handle, out_ptr)` |
| `resource_drop(handle)` | `resource_drop(handle)` |
| `ring_write(data)` | `ring_write(ptr, len)` |
| `ring_read(out_ptr, max_length)` | `ring_read(out_ptr, max)` |

字符串用 UTF-8 编码写入线性内存后以 `(ptr, len)` 传给宿主；句柄均为 `int`，`0` 表示失败。`resource_read` 与 `ring_read` 返回实际写入的字节数，数据由宿主写进调用方给出的 `out_ptr`，可用 `memory.read_bytes(out_ptr, length)` 取回。

## 用法

```python
from wac_sdk import Wac, MemoryView

# host_imports 是 `wac` 命名空间对象，也可以是 {"wac": namespace} 或按函数名索引的字典。
wac = Wac(host_imports, bytearray(8192))

wac.log("插件已启动")                        # UTF-8 (ptr, len)
service = wac.provide("echo", "echo_fn")    # 0 表示注册失败
arg = wac.resource_new("中文参数")
result = wac.call(service, arg)
wac.resource_drop(arg)
```

`Wac(hostImports, memory)` 只使用显式传入的 imports 与内存，**没有全局单例**；每个实例都有自己的 scratch 游标。scratch 区默认从偏移 `1024` 起按 4 字节对齐向后分配，空间不足时自动 `memory.grow()`。`MemoryView` 可包装 `bytearray` 或 `memoryview`，提供 `write_bytes(ptr, data)`、`read_bytes(ptr, length)` 和 `grow(pages)`（返回增长前的页数，与 `WebAssembly.Memory.grow` 一致）。真实 guest 中应为输出缓冲区（例如 `resource_read` 的 `out_ptr`）保留独立区域，避免与 wasm 自身堆栈混淆。

## 测试

在仓库根目录执行：

```text
python3 -m unittest discover -s sdk/python/test
sdk/python/test/run.sh
```

测试用 mock `HostImports` 与 `bytearray` 内存，断言 13 个 API 的参数编码（包含中文 UTF-8 字节）、返回值和 `resource_read` 写入内存。`run.sh` 输出 `PASS` 或 `FAIL`。无需安装包，也无需联网。

## componentize-py 路径与适配层

`componentize-py` 根据 `wit/cordis.wit` 生成 **Component Model 组件**；绑定代码通常落在各 SDK 的 `generated/` 目录（若存在）。这些 `generated/` 内容是 Component Model 的**前向兼容预览**，只用于未来的组件化构建，**不是**当前 `wac-host` 的导入 / 导出契约。

当前 host 需要的是 core wasm 的 Flat ABI，因此 **componentize-py 产出的 component 与当前 host 之间需要适配层，不能声称直接互通**。适配层的职责：

1. 在 core wasm shim 中从链接器拿到模块名 `wac` 下的 13 个 host 函数；
2. 导出 `memory`，并把 host imports 收集成 `HostImports` 协议形状的对象；
3. 用 `Wac` 包装后，把 `apply` / `dispose` 及 provider、event handler、cleanup 函数绑定为 core wasm 导出；
4. 在 Component Model 组件与上述 core wasm 导出之间转发字符串 `(ptr, len)` 与整数句柄。

`examples/provider.py` 展示了 Python 侧如何定义 host imports 类型、导出 `apply` / `dispose` / `echo_fn`，以及 `apply` 中调用 `wac.provide("echo", "echo_fn")`。其中 `create_plugin()` 返回的函数由适配层绑定到 core wasm 导出名；该文件本身不是可直接运行的 wasm 导出。
