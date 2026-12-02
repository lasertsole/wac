# wac Flat ABI（当前运行时可执行契约）

> `wit/cordis.wit` 描述的是 **Component Model 目标契约**（面向未来的组件化构建）。
> 当前 `wac-host` 实例化的是 **core wasm module**，因此各语言 SDK 必须同时实现本文定义的
> **Flat ABI**。这是真正被 wasmtime linker 注入、被 `wac.call` 跨插件桥接的线格式。
>
> 设计原则：跨边界只传 `i32/u32` 整数句柄或 UTF-8 字节的 `(ptr, len)`，
> 大对象永不复制进宿主。参数句柄由 `wac.resource_new` 创建，结果句柄由 provider 导出函数返回。

## 1. Import 表：模块名必须是 `wac`

| 函数 | 签名 | 语义 |
|---|---|---|
| `log` | `(ptr: i32, len: i32) -> void` | 写诊断日志，等价于 `ctx.logger.info` |
| `resource_new` | `(ptr: i32, len: i32) -> i32` | 将 UTF-8 字节包装成宿主 resource handle；`0` 表示失败 |
| `resource_len` | `(handle: i32) -> i32` | 读回 payload 字节长度 |
| `resource_read` | `(handle: i32, out_ptr: i32) -> i32` | 将 payload 写入线性内存，返回写入长度 |
| `resource_drop` | `(handle: i32) -> i32` | 释放句柄 |
| `ring_write` | `(ptr: i32, len: i32) -> i32` | 写入共享环形缓冲，返回写入字节数 |
| `ring_read` | `(out_ptr: i32, max: i32) -> i32` | 从共享环形缓冲读取，返回字节数 |
| `provide` | `(name_ptr: i32, name_len: i32, export_ptr: i32, export_len: i32) -> i32` | 注册函数服务；返回服务句柄 |
| `get` | `(name_ptr: i32, name_len: i32) -> i32` | 解析依赖服务；未就绪返回 `0` |
| `call` | `(service: i32, arg: i32) -> i32` | 跨插件调用 provider 导出函数，返回结果句柄 |
| `effect` | `(export_ptr: i32, export_len: i32) -> i32` | 注册 cleanup 导出函数，卸载时自动调用 |
| `on` | `(event_ptr: i32, event_len: i32, handler_ptr: i32, handler_len: i32) -> i32` | 注册事件处理器导出函数 |
| `emit` | `(event_ptr: i32, event_len: i32, arg: i32) -> void` | 向事件总线发出 payload 句柄 |

## 2. Export 表：插件必须导出

| 导出 | 签名 | 说明 |
|---|---|---|
| `memory` | wasm linear memory | 所有 `(ptr, len)` 都指向它 |
| `apply` | `() -> i32` | Cordis `apply(ctx)`；返回 `0` 表示成功 |
| `dispose` | `() -> i32` | 可选；插件卸载时调用 |
| provider 函数 | `(arg_handle: i32) -> i32` | 由 `provide(name, "fn")` 注册，可被其它 wasm 调用 |
| event handler | `(arg_handle: i32) -> void` | 由 `on(event, "fn")` 注册 |
| cleanup | `() -> void` | 由 `effect("fn")` 注册，宿主逆序展开 |

## 3. Cordis 语义到 Flat ABI 的映射

| Cordis 写法 | SDK 高层 API | Flat ABI 调用 |
|---|---|---|
| `ctx.provide('tools', impl)` | `provide("tools", "impl")` | `wac.provide` |
| `ctx.tools.search(q)` | `call(get("tools"), resource_new(q))` | `wac.get` + `wac.resource_new` + `wac.call` |
| `ctx.effect(dispose)` | `effect("cleanup")` | `wac.effect` |
| `ctx.on('turn', fn)` | `on("turn", "fn")` | `wac.on` |
| `ctx.emit('turn', data)` | `emit("turn", resource_new(data))` | `wac.emit` |

## 4. 测试矩阵

`scripts/test-sdks.sh` 按工具链可用性执行：

- **强校验**：Rust（原生单测 + wasm 构建）、C/C++（gcc/g++ 链接 mock host 后运行）、
  Python（unittest）、JS/TS（node 注入 mock import object）。
- **CI 校验**：Go / Java / C# 需要各自工具链；本地缺失时脚本输出 `SKIP`，
  GitHub Actions 矩阵会安装工具链后执行同一套测试。
- **静态校验**：`scripts/check-sdk-contract.py` 检查每个 SDK 是否包含全部导入/导出符号。

## 5. 与 Component Model 的关系

```text
语言源码 ──wit-bindgen / componentize-*──> component wasm  (wit/cordis.wit)
        ──lang SDK (本文) ─────────────> core wasm         (wac Flat ABI)
                                           │
                                           ▼
                                      wac-host + wasmtime
```

两条路径共享同一套 Cordis 语义；当前版本以 Flat ABI 为**运行时真相源**，
Component Model 绑定保存在 `sdk/*/generated/` 作为前向兼容预览。
