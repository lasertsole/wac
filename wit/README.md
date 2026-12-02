# WIT 契约与多语言绑定生成

`cordis.wit` 是 wac 的唯一跨语言契约。宿主实现 `host` interface（导入侧），
每个插件实现 `plugin` interface（导出侧），`world wasm-plugin` 描述完整契约。

## 生成各语言绑定

```bash
# Rust
wit-bindgen rust wit/cordis.wit --out-dir crates/wac-plugin-sdk/src/generated
# 或用 cargo-component 直接构建组件
cargo component build --manifest-path examples/rust-plugin/Cargo.toml

# C / C++ → 生成 .h + .c，配合 wasi-sdk 编译
wit-bindgen c wit/cordis.wit --out-dir examples/c-plugin/generated
clang --target=wasm32-wasi -c plugin.c generated/cordis.c

# Go / TinyGo
wit-bindgen go wit/cordis.wit --out-dir examples/go-plugin/generated
tinygo build -o plugin.wasm -target=wasip2 ./plugin.go

# Python（消费宿主 / 组件化两个方向）
wit-bindgen python wit/cordis.wit --out-dir examples/python-plugin/generated
componentize-py -d wit/cordis.wit -w wasm-plugin componentize app -o plugin.wasm

# JavaScript / TypeScript
npx jco wit wit/cordis.wit
npx jco componentize app.mjs -w wit/cordis.wit -o plugin.wasm

# Java / C#（社区 wit-bindgen 后端 / jco 桥接，见 docs/ARCHITECTURE.md 语言适配表）
```

## 依赖声明

插件在 `meta()` 中返回 `inject` 列表（服务名）。宿主据此做依赖拓扑排序，
服务就绪前不调用 `apply()`；服务消失则走 `UNLOADING → DISPOSED`，恢复后重载。
这与 DeepSeek Harness 使用 cordis 的方式一致。
