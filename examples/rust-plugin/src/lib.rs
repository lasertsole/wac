//! Rust 插件示例：实现 wac:cordis/plugin 接口（严格对齐 wit/cordis.wit）。
//! 生产构建：cargo component build → wasm-tools component new → .wasm 组件。

#[allow(warnings)]
mod bindings;

use bindings::exports::wac::cordis::plugin::{Guest, Metadata};
use bindings::wac::cordis::types::Error;

struct Plugin;

impl Guest for Plugin {
    /// 静态元数据：宿主在实例化前读取，用于依赖拓扑排序。
    fn meta() -> Metadata {
        Metadata {
            name: "rust-search-plugin".into(),
            // 声明依赖：`tools` 就绪前宿主不会调用 apply()。
            inject: vec!["tools".into()],
            isolate: String::new(),
        }
    }

    fn apply() -> Result<(), Error> {
        // 通过 host interface 注册能力（wit-bindgen 生成绑定）：
        //   let h = bindings::wac::cordis::host::resource_new(&payload);
        //   bindings::wac::cordis::host::provide("rust_tool", &h);
        // 大对象只传 resource handle，payload 留在宿主（零拷贝）。
        Ok(())
    }

    fn dispose() -> Result<(), Error> {
        // 通过 ctx 注册的 effect 由宿主自动逆序展开；这里只做组件内清理。
        Ok(())
    }
}

bindings::export!(Plugin with_types_in bindings);
