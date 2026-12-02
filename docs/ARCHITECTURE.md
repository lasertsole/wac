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

## 1.5 精确映射：插件、功能依赖与注册机制

这是最容易做错的地方，逐条对齐（已由端到端测试证明）：

| dsh cordis 中的事实 | wac 中的对应物 | 证据 |
|---|---|---|
| **一个插件** = 一个 `apply(ctx)` 模块 | **一个 WASM 模块实例**（一个 `.wasm` → 一个 `Store`+`Instance`） | `WasmPlugin` 实现 `PluginRuntime` |
| 插件 A 的功能依赖插件 B 的功能 | **WASM A 调用 WASM B 导出的函数**（经 host 桥接，跨 Store） | 测试 `wasm_function_calls_another_wasm_function` |
| `ctx.provide('tools', impl)` | `wac.provide(name, export_fn)` — 注册的是**函数服务**，不是数据 | `WasmService{provider, export_fn}` |
| `ctx.tools.xxx(...)`（消费方调用） | `wac.get(name)` → 服务句柄；`wac.call(svc_handle, arg_handle)` → 进入提供方函数 | host `call` 桥接 |
| 服务是可调用能力，不是被动数据 | 服务句柄指向函数；参数/结果用 `resource` 句柄零拷贝传递 | ResourceTable + u32 handle |
| `ctx.effect(cleanup)` | `wac.effect(cleanup_export_fn)` — 卸载时调用该导出函数 | 测试 `effect_and_event_registration_fire_and_unwind` |
| `ctx.on(event, handler)` / `ctx.emit` | `wac.on(event, handler_export_fn)` / `wac.emit(event, arg_handle)` | 同上 |
| 依赖消失自动卸载 | provider 卸载 → 函数服务撤销 → consumer 走 `UNLOADING→DISPOSED` | 测试 `removing_provider_function_unloads_consumer` |

**为什么需要 host 桥接**：wasmtime 中每个插件实例绑定在自己的 `Store` 上，wasm 无法直接调用另一个 Store 的函数。host 维护 `InstanceRegistry`，`wac.call` 时查到提供方的活实例，在其 Store 内调用导出函数。参数用整数句柄传递，大 payload 留在 ResourceTable，不跨边界复制。

**实例生命周期**：插件实例在 `apply()` 时创建并常驻注册表（ACTIVE 期间），这样其它插件才能调用它的服务函数；`dispose()` 时调用导出函数并从注册表移除；effect 的 disposer 持有自己的实例 Arc，所以即使实例已从注册表移除，卸载时的 cleanup 仍能执行。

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

## 4. 跨语言机制：两层契约

本仓库有**两层**跨语言契约，不能混为一谈：

1. **`wit/cordis.wit` — Component Model 目标契约**
   定义 `world wasm-plugin`：`import host`（service/payload/event/batch/stream/resource）
   与 `export plugin`（`meta`/`apply`/`dispose`）。它面向未来的组件化构建，
   并由 `wit-bindgen` / `componentize-*` 生成前向兼容绑定。
2. **`sdk/ABI.md` — 当前运行时的可执行真相源**
   当前 `wac-host` 用 wasmtime 实例化 **core wasm module**，linker 注入模块名 `wac` 的
   13 个扁平函数；跨边界只传 `u32` 句柄和 UTF-8 `(ptr, len)`。
   所有 `sdk/<lang>/` 都实现这一层，并被同一套端到端测试驱动。

| 语言 | SDK 目录 | 当前验证方式 | Component Model 路径 |
|---|---|---|---|
| Rust | `sdk/rust/` | native mock 单测 + `wasm32-unknown-unknown` 构建 + `wac run` 跨插件互调 | `wit-bindgen rust` |
| C | `sdk/c/` | gcc 链接 mock host 运行 13 项断言 | `wit-bindgen c` |
| C++ | `sdk/cpp/` | g++ 链接 mock host 运行 RAII/API 断言 | `wit-bindgen cpp` |
| Go | `sdk/go/` | `go test`（mock build tag）+ `GOOS=wasip1 GOARCH=wasm` 构建 | `wit-bindgen-go`（独立工具） |
| Python | `sdk/python/` | `unittest`（mock imports + bytearray memory） | `componentize-py`（需适配层） |
| JS / TS | `sdk/javascript/` | node 注入 mock import object，13 项断言 | `jco` / `componentize-js` |
| Java | `sdk/java/` | `javac` + `java` 运行 `WacTest`（Host 注入） | TeaVM-WASI / JNI 桥（官方后端已移除） |
| C# | `sdk/csharp/` | gcc mock `libwac.so` + `dotnet run` 断言 | NativeAOT-wasm 自定义导入（实验性） |

> `wit-bindgen-cli 0.46.0` 的 in-tree 后端为 rust / c / cpp / csharp / moonbit /
> tiny-go(deprecated)；Go 使用独立的 `go.bytecodealliance.org/cmd/wit-bindgen-go`。
> Java 的 TeaVM 后端已从官方 wit-bindgen 移除，Python/JS 走 `componentize-*` 生态。
> 因此 **Flat ABI 才是所有语言都可执行的共同分母**。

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
- `wasm32-wasip2` target 与 `wasm-tools` 需另行安装，生产构建 Component Model 组件前需准备。
- Component Model resource 的跨组件所有权转移需语言绑定支持；core-wasm 整数 handle 路径无此限制。
- 池化分配器在受限地址空间需关闭（`EngineOptions.pooling=false`）。
- Java 官方 wit-bindgen 后端已移除；C# NativeAOT-wasm 自定义导入仍属实验路径。
  两者的 SDK 已在 JVM / native mock 层面完成 API 与 ABI 测试，生产 wasm 产物需按各自 README 桥接。
- Python/JS 的 `componentize-*` 产物是 component，当前 core-wasm host 需要 Flat ABI 适配层；
  本仓库的 SDK 直接在语言层实现 Flat ABI，避免把适配问题留给最终用户。

---

## 7. 验证状态

```
cargo test --workspace
  wac-core  : 7 passed（依赖门控/自动卸载重载/effect 逆序/四模式事件/isolate/HMR/循环依赖）
  wac-host  : 9 passed（零拷贝通道 5 + manifest 2 + engine 2）
  integration: 4 passed（WASM 函数互调/卸载级联/effect+事件注册/manifest）
总计 20 passed, 0 failed

bash scripts/test-sdks.sh all
  contract : 8 个 SDK 全部包含 13 个 Flat ABI 符号
  rust     : 6 单测 + wasm 构建 + wac run 跨插件互调 PASS
  c / cpp  : gcc/g++ mock host 断言 PASS
  python   : 11 unittest PASS
  javascript: 13 API node 断言 PASS
  go / java / csharp: go test + wasm 构建 / javac+WacTest / gcc mock+dotnet 全部 PASS
```

运行方式：
```bash
cd wac
cargo test --workspace
bash scripts/test-sdks.sh all
```
