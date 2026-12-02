//! wac CLI — 加载 manifest 并编排 WASM 插件树。
//!
//! 用法：
//!   wac validate <manifest.yml>      校验插件树并打印拓扑
//!   wac run <manifest.yml>           加载并激活插件树
//!   wac dump-config <manifest.yml>  打印合并后的配置树（类 dsh --dump-config）

use anyhow::{anyhow, Result};
use std::path::Path;
use std::sync::Arc;
use wac_core::fiber::FiberState;
use wac_core::Context;
use wac_host::channel::{ResourceTable, SharedRing};
use wac_host::engine::{build_engine, EngineOptions};
use wac_host::manifest::Manifest;
use wac_host::WasmPlugin;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        print_usage();
        return Ok(());
    }
    let command = args[1].as_str();
    let path = Path::new(&args[2]);
    let manifest = Manifest::from_file(path)?;

    match command {
        "validate" | "dump-config" => {
            let entries = manifest.flatten();
            println!("插件树 ({} 个节点):", entries.len());
            for e in &entries {
                let dep = if e.inject.is_empty() {
                    "-".to_string()
                } else {
                    e.inject.join(",")
                };
                let iso = if e.isolate.is_empty() {
                    "global"
                } else {
                    &e.isolate
                };
                println!(
                    "  [{}] {}  inject=[{}]  isolate={}  wasm={}",
                    e.id,
                    e.name,
                    dep,
                    iso,
                    if e.wasm.is_empty() { "-" } else { &e.wasm }
                );
            }
            if command == "dump-config" {
                println!("\n配置树:");
                for e in &entries {
                    println!("  {}: {}", e.id, serde_json::to_string(&e.config)?);
                }
            }
        }
        "run" => {
            // 受限地址空间下关闭池化；生产可通过环境变量开启。
            let opts = EngineOptions {
                pooling: std::env::var("WAC_POOLING").ok().as_deref() == Some("1"),
                cache: true,
                ..Default::default()
            };
            let engine = build_engine(&opts)?;
            let resources = Arc::new(ResourceTable::new());
            let ring = Arc::new(SharedRing::new(1 << 20));
            let registry: wac_host::InstanceRegistry =
                Arc::new(std::sync::Mutex::new(Default::default()));
            let trace: Arc<std::sync::Mutex<Vec<String>>> =
                Arc::new(std::sync::Mutex::new(Vec::new()));
            let ctx = Context::new();

            let entries = manifest.flatten();
            for e in &entries {
                if e.wasm.is_empty() {
                    continue; // 纯服务提供者由宿主提供，无 WASM 载体
                }
                let bytes =
                    std::fs::read(&e.wasm).map_err(|err| anyhow!("读取 {} 失败: {err}", e.wasm))?;
                let spec = wac_core::PluginSpec::new(&e.name)
                    .inject(&e.inject.iter().map(|s| s.as_str()).collect::<Vec<_>>())
                    .isolate(&e.isolate);
                let plugin = WasmPlugin::new(
                    &engine,
                    &bytes,
                    spec,
                    Arc::clone(&resources),
                    Arc::clone(&ring),
                    Arc::clone(&registry),
                    Arc::clone(&trace),
                )?;
                ctx.plugin(Arc::new(plugin))?;
            }

            println!("插件树已启动。状态:");
            for name in ctx.plugin_names() {
                let state = ctx.fiber_state(&name).map(state_label).unwrap_or("UNKNOWN");
                println!("  {name}: {state}");
            }
        }
        _ => {
            print_usage();
            return Err(anyhow!("未知命令: {command}"));
        }
    }
    Ok(())
}

fn state_label(s: FiberState) -> &'static str {
    match s {
        FiberState::Pending => "PENDING",
        FiberState::Loading => "LOADING",
        FiberState::Active => "ACTIVE",
        FiberState::Unloading => "UNLOADING",
        FiberState::Disposed => "DISPOSED",
        FiberState::Failed => "FAILED",
    }
}

fn print_usage() {
    eprintln!(
        "用法:\n  wac validate <manifest.yml>\n  wac run <manifest.yml>\n  wac dump-config <manifest.yml>"
    );
}
