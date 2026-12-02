# wac — WebAssembly Assembly Cordis

[![CI](https://github.com/lasertsole/wac/actions/workflows/ci.yml/badge.svg)](https://github.com/lasertsole/wac/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.98%2B-orange.svg)](https://www.rust-lang.org/)
[![Tests](https://img.shields.io/badge/tests-20%20passed-brightgreen.svg)](#验证)

> **把 WASM 像 DeepSeek Harness 使用 cordis 那样编排。**
>
> 与 dsh 的 vendored Koishi cordis 语义等价、但插件载体换成 WASM 组件的跨语言编排内核。
> 任意主流语言（Rust / C / C++ / Go / Python / Java / C# / JS）写插件 → 编译成 WASM →
> 跨语言相互依赖、热替换、可逆清理。

## 🎯 精确映射（核心）

| dsh cordis | wac |
|---|---|
| 一个插件 (`apply(ctx)`) | 一个 WASM 模块实例 |
| 插件 A 依赖插件 B 的**功能** | **WASM A 调用 WASM B 导出的函数**（host 桥接，跨 Store） |
| `ctx.provide('tools', impl)` | `wac.provide(name, export_fn)` — 注册**函数服务** |
| `ctx.tools.xxx(...)` | `wac.get(name)` + `wac.call(svc_handle, arg_handle)` |
| `ctx.effect` / `ctx.on` / `ctx.emit` | `wac.effect` / `wac.on` / `wac.emit` |
| 依赖消失自动卸载 | provider 卸载 → 函数服务撤销 → consumer 自动 `DISPOSED` |

服务是**可调用能力**而非被动数据；参数/结果用整数句柄零拷贝传递。详见 [架构文档 §1.5](docs/ARCHITECTURE.md#15-精确映射插件功能依赖与注册机制)。

## ✨ 特性

- **cordis 语义等价** — Context / Service / `inject` 依赖注入 / `effect` 可逆副作用 / Fiber 状态机 / `isolate` 分组 / 四模式事件，与 DeepSeek Harness 的 cordis 一一映射
- **真正跨语言** — 一份 [`wit/cordis.wit`](wit/cordis.wit) 契约，各语言用 `wit-bindgen` 生成绑定，插件间可跨语言互相调用功能
- **零拷贝通信** — 实现 WASM 官方推荐的 4 条手段：批量传参 / resource handle / shared memory / stream，规避 Canonical ABI 跨边界拷贝
- **生产级运行时** — 基于 wasmtime，支持 AOT 预编译 `.cwasm`、编译缓存、池化分配器、async 多路复用
- **声明式插件树** — 类 dsh `cordis.yml` 的 manifest，支持 group/isolate、patch 配置合并、HMR 热替换
- **可逆副作用** — 插件卸载自动展开所有通过 ctx 注册的 effect，无需手写 dispose

## 🚀 快速开始

```bash
git clone https://github.com/lasertsole/wac.git && cd wac
cargo test --workspace     # 20 个测试全过
cargo run -p wac-cli -- validate examples/manifest.example.yml
cargo run -p wac-cli -- dump-config examples/manifest.example.yml

# 真实加载两个 WASM 插件并编排（输出 provider-online → consumer-ok，两者 ACTIVE）
cargo run -p wac-cli -- run examples/manifest.runnable.yml
```

## 📚 内容导航

| 文档 | 内容 |
|---|---|
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 完整架构：cordis 原语映射、分层、Fiber 状态机、WIT 跨语言契约、与 dsh 差异 |
| [docs/ZERO-COPY.md](docs/ZERO-COPY.md) | **回答「WASM 通信复制慢，官方怎么解决」**：Canonical ABI 边界税 + 官方 4 手段 + wac 实现 |
| [wit/cordis.wit](wit/cordis.wit) | 唯一跨语言契约（world wasm-plugin） |
| [wit/README.md](wit/README.md) | 各语言 wit-bindgen 生成命令 |
| [examples/](examples/) | Rust / C / WAT 插件示例 + manifest |

## 📁 项目结构

```
wac/
├── crates/
│   ├── wac-core/   纯 Rust cordis 语义内核（Context/Service/Effect/Event/Fiber）
│   ├── wac-host/   wasmtime 宿主（host functions/WASM 生命周期/零拷贝通道/manifest）
│   └── wac-cli/    validate / run / dump-config
├── wit/            cordis.wit 跨语言契约
├── docs/           架构 + 零拷贝专题
└── examples/       多语言插件示例
```

## 🧠 核心结论

cordis 的本质是 **IoC 容器 + 插件生命周期 + 事件总线 + 可逆副作用**；
WASM 用 **WIT 契约 + resource handle + shared memory** 承载这套语义，
跨语言能力由 `wit-bindgen` 提供，性能瓶颈靠**接口设计（批量/resource/流）**解决，而非换运行时。

## ✅ 验证

```
cargo test --workspace
  wac-core   : 7 passed  （依赖门控 / 自动卸载重载 / effect 逆序 / 四模式事件 / isolate / HMR / 循环依赖）
  wac-host   : 9 passed  （零拷贝通道 5 + manifest 2 + engine 2）
  integration: 4 passed  （WASM 函数互调 / 卸载级联 / effect+事件注册 / manifest）
总计 20 passed, 0 failed
```

## ⚠️ 已知限制

- 生产级 WIT 组件构建需 `wasm32-wasip2` target 与 `wasm-tools`（本机未装，端到端用 core-wasm WAT 验证同一套语义）
- 受限地址空间下池化分配器需关闭（`EngineOptions.pooling=false`），生产可开启
- Java / C# 的 wit-bindgen 后端成熟度低于 Rust / C / JS，可用 jco 桥接兜底

## 📄 License

Apache-2.0
