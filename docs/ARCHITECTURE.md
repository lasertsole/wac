# wac — 跨语言 WASM 插件编排架构

> 目标：把 WebAssembly 模块像 DeepSeek Harness (dsh) 使用 cordis 那样编排——
> 插件可以用任意主流语言编写，编译成 WASM 后跨语言相互依赖、热替换、可逆清理。
> 语义与 dsh 的 vendored Koishi cordis **等价**，载体从 JS 模块换成 WASM 组件。

---

## 1. 参考基准：dsh 如何使用 cordis

调研确认（findharness.com 源码解析 + 本地 `cordis.patch.yml` 实证），dsh 的 cordis 有 7 个核心原语，wac 逐一对齐：

| dsh / cordis 原语 | 语义 | wac 对应实现 |
|---|---|---|
| `Context` (`ctx`) | 插件能力门面，`ctx.tools`/`ctx.llm` | `wac_core::Context` |
| `Service` | 插件暴露的可注入能力，挂 `ctx.<name>` | `ServiceRegistry` + `ctx.provide()` |
| `inject: ['tools']` | 依赖声明；就绪前不 apply，消失则卸载 | `PluginSpec.inject` + Fiber 依赖解析 |
| `ctx.effect()` | 可逆副作用，卸载自动撤销 | `EffectScope` + `Disposer`（逆序展开） |
| `Fiber` 状态机 | `PENDING→LOADING→ACTIVE→UNLOADING→DISPOSED` | `FiberState` + `resolve()` 不动点循环 |
| `isolate:` 分组 | 服务限定给插件子集，各自独立实例 | `ServiceKey{isolate,name}` |
| 类型化事件 | emit/waterfall/parallel/serial 四模式 | `EventBus` 四方法 |
| 能力接缝 seam | Definition + Provider + Consumer | WIT interface + provider/consumer 插件 |
| `cordis.yml` | 声明式插件树 + patch 热替换 | `Manifest` + `apply_patch` + `reload` |

dsh 的关键设计主张同样成立：**插件注册是可逆副作用**，不是永久修改；**不存在特权内核**，模型适配器/工具/会话日志/Agent loop 全是插件。

---

## 2. 分层架构

```
┌─────────────────────────────────────────────────────────────────┐
│  L4  插件（任意语言）                                             │
│  Rust / C / C++ / Go / Python / Java / C# / JS                   │
│  各自用 wit-bindgen 从 cordis.wit 生成绑定 → 编译成 .wasm         │
└────────────────────────┬────────────────────────────────────────┘
                         │ WIT world: wasm-plugin
                         │ import host / export plugin
┌────────────────────────▼────────────────────────────────────────┐
│  L3  wac-host（wasmtime）                                        │
│  · HostState + host functions（log/provide/get/resource/ring）    │
│  · WasmPlugin 实现 PluginRuntime，apply/dispose 绑定生命周期      │
│  · engine: AOT 预编译 / 池化 / 共享内存配置                        │
│  · manifest: 类 cordis.yml 插件树解析 + patch                     │
└────────────────────────┬────────────────────────────────────────┘
                         │ PluginRuntime trait / ServiceValue
┌────────────────────────▼────────────────────────────────────────┐
│  L2  wac-core（运行时无关，纯 Rust）                              │
│  · Context / ServiceRegistry / EffectScope / EventBus / Fiber    │
│  · resolve() 依赖拓扑不动点 + 状态机 + 自动卸载重载                │
└─────────────────────────────────────────────────────────────────┘
```

**为什么拆 core/host**：cordis 语义与 WASM 运行时解耦。core 可独立测试（已 7 个测试），
host 只负责「把 WASM 实例接进 core」。换运行时（wasmer/wasm3）只需重写 L3。

---

## 3. 插件生命周期（与 dsh Fiber 等价）

```
register(spec)
    │
    ▼
 PENDING ──deps ready──▶ LOADING ──apply() ok──▶ ACTIVE
    ▲                      │                       │
    │                      │ apply() err           │ deps disappear
    │                      ▼                       ▼
    └────deps recovered── DISPOSED ◀──────── UNLOADING
                              ▲                    │
                              └──── dispose() ─────┘
                                   + effect 逆序展开
                          
 FAILED ◀── apply error （恢复依赖后可重新 LOADING）
```

关键点（与 dsh 一致）：
1. `inject` 声明的服务全部就绪才调用 `apply()`。
2. 服务消失 → 消费者自动 `UNLOADING → DISPOSED`；恢复 → 重新 `LOADING → ACTIVE`。
3. 通过 ctx 注册的一切（服务、事件、effect）在卸载时自动撤销。
4. `reload()` 复用同一状态转移路径实现 HMR（替换插件无需重启）。

`resolve()` 采用**不动点循环**：provider 在 `apply()` 内才提供服务，所以单遍扫描不够；
循环直到没有新状态变化，支持任意深度的依赖链和循环依赖（循环依赖保持 PENDING，不死锁）。

---

## 4. 跨语言机制：WIT 是唯一契约

`wit/cordis.wit` 定义 `world wasm-plugin`：
- **import host**：插件调用的宿主能力（service/payload/event/batch/stream/resource）
- **export plugin**：插件实现的 `meta()` / `apply()` / `dispose()`

各语言用 `wit-bindgen` 从同一份 WIT 生成两端绑定，因此**语言无关**：

| 语言 | 插件侧工具链 | 目标 |
|---|---|---|
| Rust | `cargo component` / `wit-bindgen` | `wasm32-wasip2` 组件 |
| C / C++ | `wit-bindgen c` + `wasi-sdk` | `.wasm` 组件 |
| Go | `wit-bindgen go` / TinyGo | `wasip2` 组件 |
| Python | `componentize-py` | `.wasm` 组件 |
| JS / TS | `jco componentize` | `.wasm` 组件 |
| Java / C# | 社区 wit-bindgen 后端 / jco 桥接 / wasmtime 宿主侧调用 | `.wasm` 组件 |

> 生产提示：Component Model 需要 `wasm32-wasip2` target 与 `wasm-tools component new`；
> 本仓库的端到端测试用 core-wasm WAT 模块验证同一套语义（整数 handle ABI），
> 因为 core-wasm 工具链最稳定且同样跨语言。

---

## 5. 通信与性能

见 [ZERO-COPY.md](ZERO-COPY.md) —— 专门回答「WASM 之间复制信息慢，官方怎么解决」。

简述四条通道（都在 `wac-host/src/channel.rs` 实现并测试）：
1. **ResourceTable**（resource handle）— 只传 u32 句柄，大对象留在宿主/提供方。
2. **BatchQueue**（批量）— 一次大调用替代 N 次小调用。
3. **SharedRing**（共享线性内存）— 组件 import 同一块 shared Memory，直接读写同一物理字节。
4. **StreamChannel**（流式）— 大 payload 分块读写，不整份拷贝。

---

## 6. 与 dsh 的差异与取舍

| 维度 | dsh (cordis/JS) | wac (WASM) |
|---|---|---|
| 插件载体 | JS/TS 模块 | WASM 组件（跨语言） |
| 隔离 | 同一 JS 进程 | WASM 线性内存沙箱 |
| 依赖注入 | `ctx.<name>` 属性 | Host function + resource handle |
| 热替换 | HMR 重载模块 | 重新实例化 WASM 组件 |
| 副作用清理 | disposer | disposer（WASM 侧 dispose + core 侧 effect） |
| 边界开销 | 函数调用 | Canonical ABI lift/lower（见 ZERO-COPY.md） |

**已知限制**：
- `wasm32-wasip2` target 与 `wasm-tools` 需另行安装（当前环境未装），生产构建组件前需准备。
- Component Model resource 的跨组件所有权转移需语言绑定支持；core-wasm 整数 handle 路径无此限制。
- 池化分配器在受限地址空间需关闭（`EngineOptions.pooling=false`）。
- C#/Java 的 wit-bindgen 后端成熟度低于 Rust/C/JS，生产可用 jco 桥接或 wasmtime 宿主侧调用兜底。

---

## 7. 验证状态

```
cargo test --workspace
  wac-core  : 7 passed（依赖门控/自动卸载重载/effect 逆序/四模式事件/isolate/HMR/循环依赖）
  wac-host  : 9 passed（零拷贝通道 5 + manifest 2 + engine 2）
  integration: 3 passed（真实 WASM 插件编排/卸载级联/manifest 解析）
总计 19 passed, 0 failed
```

运行方式：
```bash
cd wac
cargo test --workspace
```
