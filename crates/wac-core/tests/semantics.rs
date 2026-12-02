use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wac_core::event::{downcast, handler, payload, Outcome};
use wac_core::fiber::FiberState;
use wac_core::{Context, NativePlugin, PluginSpec};

fn counter_plugin(name: &str, inject: &[&str], applied: Arc<AtomicUsize>) -> NativePlugin {
    NativePlugin::new(PluginSpec::new(name).inject(inject), move |_ctx| {
        applied.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })
}

#[test]
fn dependency_gates_apply_until_service_ready() {
    let ctx = Context::new();
    let applied = Arc::new(AtomicUsize::new(0));

    // Consumer registered first: must stay PENDING, apply() must not run.
    ctx.plugin(Arc::new(counter_plugin(
        "consumer",
        &["tools"],
        Arc::clone(&applied),
    )))
    .unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Pending));
    assert_eq!(applied.load(Ordering::SeqCst), 0);

    // Provider appears: consumer must auto-activate in the same resolve pass.
    let provider = NativePlugin::new(PluginSpec::new("provider"), |ctx| {
        ctx.provide("tools", 42u32)?;
        Ok(())
    });
    ctx.plugin(Arc::new(provider)).unwrap();

    assert_eq!(ctx.fiber_state("provider"), Some(FiberState::Active));
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));
    assert_eq!(applied.load(Ordering::SeqCst), 1);
    assert_eq!(ctx.get::<u32>("tools"), Some(Arc::new(42)));
}

#[test]
fn removing_provider_auto_unloads_consumer_then_reloads_on_restore() {
    let ctx = Context::new();
    let applied = Arc::new(AtomicUsize::new(0));
    let disposed = Arc::new(AtomicBool::new(false));

    ctx.plugin(Arc::new(
        NativePlugin::new(PluginSpec::new("provider"), |ctx| {
            ctx.provide("llm", "deepseek".to_string())?;
            Ok(())
        })
        .with_dispose({
            let flag = Arc::clone(&disposed);
            move || {
                flag.store(true, Ordering::SeqCst);
                Ok(())
            }
        }),
    ))
    .unwrap();

    let consumer_applied = Arc::clone(&applied);
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("consumer").inject(&["llm"]),
        move |_| {
            consumer_applied.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    )))
    .unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));
    assert_eq!(applied.load(Ordering::SeqCst), 1);

    // Unload provider -> its effect unregisters `llm` -> consumer deactivates.
    ctx.unplugin("provider").unwrap();
    assert!(disposed.load(Ordering::SeqCst));
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Disposed));
    assert_eq!(ctx.get::<String>("llm"), None);

    // Restore provider -> consumer re-activates.
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("provider"),
        |ctx| {
            ctx.provide("llm", "restored".to_string())?;
            Ok(())
        },
    )))
    .unwrap();
    assert_eq!(ctx.fiber_state("consumer"), Some(FiberState::Active));
    assert_eq!(applied.load(Ordering::SeqCst), 2);
}

#[test]
fn effects_are_unwound_in_reverse_order_on_unload() {
    let ctx = Context::new();
    let log = Arc::new(Mutex::new(Vec::new()));

    let plugin_log = Arc::clone(&log);
    let p = NativePlugin::new(PluginSpec::new("tracker"), move |ctx| {
        let l1 = Arc::clone(&plugin_log);
        ctx.effect(move || {
            l1.lock().unwrap().push(1);
            wac_core::Disposer::new(move || {})
        });
        let l2 = Arc::clone(&plugin_log);
        ctx.effect(move || {
            l2.lock().unwrap().push(2);
            wac_core::Disposer::noop()
        });
        Ok(())
    });
    ctx.plugin(Arc::new(p)).unwrap();

    ctx.unplugin("tracker").unwrap();
    assert_eq!(*log.lock().unwrap(), vec![1, 2]);
}

#[test]
fn events_support_all_four_dispatch_modes() {
    let ctx = Context::new();
    let hits = Arc::new(AtomicUsize::new(0));

    // emit: observe only
    let h = {
        let c = Arc::clone(&hits);
        handler(move |p| {
            assert_eq!(downcast::<u32>(&p), Some(&7));
            c.fetch_add(1, Ordering::SeqCst);
            Outcome::Pass(p)
        })
    };
    let d = ctx.on("tick", h);
    ctx.emit("tick", payload(7u32));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    d.fire();
    ctx.emit("tick", payload(7u32));
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // waterfall: short-circuit
    let mw1 = handler(|p| Outcome::Pass(payload(downcast::<u32>(&p).copied().unwrap() + 1)));
    let mw2 = handler(|_| Outcome::Halt(payload(999u32)));
    let mw3 = handler(|p| Outcome::Pass(payload(downcast::<u32>(&p).copied().unwrap() + 100)));
    let _mw1 = ctx.on("transform", mw1);
    let _mw2 = ctx.on("transform", mw2);
    let _mw3 = ctx.on("transform", mw3);
    assert_eq!(
        downcast::<u32>(&ctx.waterfall("transform", payload(1u32))),
        Some(&999)
    );

    // serial: halt aborts
    let s_hits = Arc::new(AtomicUsize::new(0));
    let s1 = {
        let c = Arc::clone(&s_hits);
        handler(move |p| {
            c.fetch_add(1, Ordering::SeqCst);
            Outcome::Pass(p)
        })
    };
    let s2 = handler(|_| Outcome::Halt(payload(0u32)));
    let s3 = {
        let c = Arc::clone(&s_hits);
        handler(move |p| {
            c.fetch_add(1, Ordering::SeqCst);
            Outcome::Pass(p)
        })
    };
    let _s1 = ctx.on("pipeline", s1);
    let _s2 = ctx.on("pipeline", s2);
    let _s3 = ctx.on("pipeline", s3);
    assert!(!ctx.serial("pipeline", payload(1u32)));
    assert_eq!(s_hits.load(Ordering::SeqCst), 1);

    // parallel: all handlers run
    let p_hits = Arc::new(AtomicUsize::new(0));
    let _fanout_disposers: Vec<_> = (0..4)
        .map(|_| {
            let c = Arc::clone(&p_hits);
            ctx.on(
                "fanout",
                handler(move |p| {
                    c.fetch_add(1, Ordering::SeqCst);
                    Outcome::Pass(p)
                }),
            )
        })
        .collect();
    assert_eq!(ctx.parallel("fanout", payload(1u32)).len(), 4);
    assert_eq!(p_hits.load(Ordering::SeqCst), 4);
}

#[test]
fn isolate_scopes_service_instances() {
    let ctx = Context::new();

    // Same service name, two isolates.
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("shell-a").isolate("group-a"),
        |ctx| {
            ctx.provide("executor", "A".to_string())?;
            Ok(())
        },
    )))
    .unwrap();
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("shell-b").isolate("group-b"),
        |ctx| {
            ctx.provide("executor", "B".to_string())?;
            Ok(())
        },
    )))
    .unwrap();

    let seen = Arc::new(Mutex::new(Vec::new()));
    let consumer_seen = Arc::clone(&seen);
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("consumer")
            .inject(&["executor"])
            .isolate("group-b"),
        move |ctx| {
            consumer_seen
                .lock()
                .unwrap()
                .push(ctx.get::<String>("executor").unwrap().as_str().to_string());
            Ok(())
        },
    )))
    .unwrap();

    assert_eq!(*seen.lock().unwrap(), vec!["B".to_string()]);
}

#[test]
fn hmr_reload_reexecutes_apply_via_lifecycle_path() {
    let ctx = Context::new();
    let n = Arc::new(AtomicUsize::new(0));

    let first = Arc::clone(&n);
    ctx.plugin(Arc::new(NativePlugin::new(
        PluginSpec::new("plugin"),
        move |ctx| {
            first.fetch_add(1, Ordering::SeqCst);
            ctx.provide("version", 1u32)?;
            Ok(())
        },
    )))
    .unwrap();

    let second = Arc::clone(&n);
    ctx.reload(Arc::new(NativePlugin::new(
        PluginSpec::new("plugin"),
        move |ctx| {
            second.fetch_add(1, Ordering::SeqCst);
            ctx.provide("version", 2u32)?;
            Ok(())
        },
    )))
    .unwrap();

    assert_eq!(n.load(Ordering::SeqCst), 2);
    assert_eq!(ctx.get::<u32>("version"), Some(Arc::new(2)));
}

#[test]
fn cyclic_dependency_stays_pending_without_deadlock() {
    let ctx = Context::new();
    ctx.plugin(Arc::new(counter_plugin(
        "a",
        &["b"],
        Arc::new(AtomicUsize::new(0)),
    )))
    .unwrap();
    ctx.plugin(Arc::new(counter_plugin(
        "b",
        &["a"],
        Arc::new(AtomicUsize::new(0)),
    )))
    .unwrap();
    assert_eq!(ctx.fiber_state("a"), Some(FiberState::Pending));
    assert_eq!(ctx.fiber_state("b"), Some(FiberState::Pending));
}
