# wac Rust SDK

该 SDK 实现 [`sdk/ABI.md`](../ABI.md) 定义的 Flat ABI。所有高层调用都落地为
`wac.*` core-wasm import；跨插件只传整数句柄，不复制大对象。

## API

```rust
let service = wac_sdk::get("web_search");
let arg = wac_sdk::resource_new_str("query");
let result = wac_sdk::call(service, arg);
let bytes = wac_sdk::resource_read_to_vec(result);
```

- `provide(name, export_fn)`：注册函数服务，等价于 `ctx.provide`
- `get(name)`：解析注入依赖，未就绪返回 `0`
- `call(service, arg_handle)`：调用 provider 插件的导出函数
- `effect(cleanup_export)` / `on(event, handler_export)` / `emit(event, arg_handle)`
- `resource_*` / `ring_*`：句柄与批量通道
- `log(message)`

## 测试

```bash
bash sdk/rust/test/run.sh
```

脚本执行三步：

1. `cargo test --manifest-path sdk/rust/Cargo.toml`（native mock host）
2. `cargo build --target wasm32-unknown-unknown --example provider`
3. `wac run sdk/rust/examples/manifest.runnable.yml`，让 Rust provider 与 WAT consumer 真实互调

`src/generated/wasm_plugin.rs` 是从 `wit/cordis.wit` 生成的 Component Model 预览绑定，
当前 core-wasm host 不直接加载它；运行时以本 SDK 的 Flat ABI 为准。
