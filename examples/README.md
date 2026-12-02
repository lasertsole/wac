# 多语言插件示例

本目录展示同一插件契约如何用不同语言实现。生产用 `wit/cordis.wit` 生成绑定；
`examples/*.wat` 是无需额外工具链、可被 wasmtime 直接加载的最小可运行版本
（端到端测试用的就是这种，语义与生产组件完全一致）。

## 目录

```
examples/
├── provider.wat              # 服务提供方：apply 时 provide("web_search", handle)
├── consumer.wat              # 消费方：inject [web_search]，apply 时 get 并校验
├── rust-plugin/              # Rust（cargo component）生产示例
│   ├── Cargo.toml
│   └── src/lib.rs
├── c-plugin/                 # C（wit-bindgen c + wasi-sdk）生产示例
│   ├── plugin.c
│   └── build.sh
└── manifest.example.yml       # 类 dsh cordis.yml 的插件树
```

## 快速验证（无需 wasm32 target）

WAT 文件已被 `crates/wac-host/tests/integration.rs` 内联并测试。也可单独跑：

```bash
cd wac && cargo test --test integration -p wac-host
```

## 生产构建（需安装 wasm32-wasip2 target + wasm-tools）

```bash
rustup target add wasm32-wasip2
cargo install wasm-tools

# Rust 插件 → 组件
cargo component build --manifest-path examples/rust-plugin/Cargo.toml
wasm-tools component new target/wasm32-wasip2/debug/rust_plugin.wasm -o examples/rust-plugin.wasm

# C 插件 → 组件
bash examples/c-plugin/build.sh

# AOT 预编译（跳过 JIT）
wasmtime compile examples/rust-plugin.wasm -o examples/rust-plugin.cwasm
```
