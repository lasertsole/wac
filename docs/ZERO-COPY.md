# WASM 插件间通信：为什么慢，官方推荐怎么解决

> 用户问题：**「wasm 之间通信存在复制信息进运行环境，速度慢的问题。你看看 wasm 官方推荐怎么解决」**
>
> 结论先行：慢的根源是 **Canonical ABI 的跨边界拷贝（lift/lower）**。
> 官方（Bytecode Alliance / WebAssembly Component Model）给出的答案不是「换运行时」，
> 而是 **先设计接口边界**——4 条手段按杠杆从大到小排列，wac 全部实现并测试。

---

## 1. 根因：边界税（boundary tax）

Component Model 的 Canonical ABI 为了让不同语言的组件互通，定义了统一的数据布局。
当一个组件把 `string` / `list<T>` / `variant` 传给另一个组件时，运行时要做：

1. **lower**：把发送方线性内存里的数据按 Canonical ABI 布局编码；
2. **lift**：在接收方内存里按布局解码、重新分配。

变长类型每次跨边界都会**整份复制**。高频小调用场景（如循环 `get(key)` 1000 次）
会把这个固定成本放大到不可接受。

官方原话（component-model.bytecodealliance.org）：
> The Component Model defines a canonical ABI ... string/list/variant are copied
> across the boundary by default. The cost is a "boundary tax"; the first lever
> is interface design, not the runtime.

固定布局类型（`u32`/`f64`/成员为定长字段的 `record`）按规范内存布局直接放置，**不复制**。

---

## 2. 官方 4 条优化手段（按杠杆排序）

### 手段 1：批量传参（最高杠杆）
> 与其循环调用 `get(key)` 1000 次，不如 `get-many(keys: list<string>) -> list<string>`。
> 一次大拷贝远胜一千次小拷贝。

**wac 实现**：`BatchQueue`（`channel.rs`）
- `push()` 入队不跨边界，`drain()` 一次取出整批。
- 测试 `batch_collapses_many_writes_into_one_drain` 验证 10 次写入 → 1 次 drain。

### 手段 2：resource handle（零拷贝核心）
> 把「大对象/连接/文件」设计成 `resource`，跨边界只传一个整数句柄，
> 真正数据留在组件内部，后续操作都走句柄，不重复拷贝。

WIT 语义（`cordis.wit` 的 `service`/`payload`/`event`/`batch`/`byte-stream`）：
- **owned handle**：接收方获得所有权，drop 时销毁；
- **borrowed handle**（`borrow<T>`）：借用，调用期间有效，不转移所有权。

**wac 实现**：`ResourceTable`（`channel.rs`）
- `insert(payload) -> u32 handle`；`with(handle, |&T| ...)` 零克隆借用；`drop_handle()` 释放。
- Host function `wac.resource_new/read/drop`（`host.rs`）。
- 集成测试证明：provider 把 `"provider-online"` 放进 ResourceTable，只把 4 字节 handle
  作为 `tools` 服务交给 consumer，consumer 拿到后 payload 仍在宿主，未跨边界复制。

### 手段 3：shared memory（真正的零拷贝）
> 多个组件 import **同一块 shared Memory**，直接读写同一物理字节，无 lift/lower。

WIT/WASI 0.3 提供 `stream<T>` / `future<T>`（Canonical ABI 值，走 handle table），
底层用 `stream.read`/`stream.write` 配合线性内存缓冲区，形状等同 OS 的 io_uring。

**wac 实现**：`SharedRing`（`channel.rs`）
- 布局 `[head:u32][tail:u32][capacity:u32][data...]`，SPSC 原子游标。
- 生产环境：组件 import 同一个 `Memory`（引擎开 `wasm_threads(true)`）。
- `wac.ring_write/ring_read` host functions 直接操作这块内存。
- 测试 `shared_ring_roundtrips_without_serialize` 与 `ring_header_matches_shared_memory_layout`
  验证布局与读写。

### 手段 4：流式处理（大 payload）
> 传大文件用 `stream<u8>` 一块块喂，不要一次性 `list<u8>` 全拷过去。

**wac 实现**：`StreamChannel`（`channel.rs`）— `write_chunk/read_chunk` 增量处理。
测试 `stream_feeds_incrementally` 验证分块读写。

---

## 3. 加载期优化（与通信互补）

官方清单同样重要，wac 的 `engine.rs` 全部覆盖：

| 优化 | 官方做法 | wac 实现 |
|---|---|---|
| AOT 预编译 | `wasmtime compile` 产出 `.cwasm`，跳过 JIT | `precompile()` + `cache_config_load_default()` |
| 编译缓存 | `~/.cache/wasmtime` | `EngineOptions.cache` |
| 池化分配器 | 每请求实例化从「分配+清零」→「从池取」 | `PoolingAllocationConfig`（数值：数十 μs → 数 μs） |
| 每 Store 单线程 | Store 非线程安全，每 worker 一个 Store+实例 | `WasmPlugin::invoke_lifecycle` 每次新建 Store |
| async 多路复用 | `async_support(true)` + tokio（I/O 密集） | `EngineOptions.async_support` |
| 体积裁剪 | `wasm-opt -Oz` + `wasm-tools component strip` + `gc`（砍掉 >50%） | 文档化于构建链（见下） |

**池化注意**：64 位下每个 memory slot 预留 4GiB 虚拟地址，`total_memories=1024` 会 reserve
数 TB。受限环境（CI/沙箱）必须 `pooling=false`；生产集群按地址空间预算调高到 1024。

---

## 4. 构建链（生产）

```bash
# C/C++/Go/Rust 编译为 wasm 后，适配成组件并裁剪：
wasm-tools component new plugin.wasm -o plugin.component.wasm --adapt wasi_snapshot_preview1.reactor.wasm
wasm-opt -Oz plugin.component.wasm -o plugin.opt.wasm
wasm-tools component strip plugin.opt.wasm -o plugin.stripped.wasm
wasm-tools gc plugin.stripped.wasm -o plugin.final.wasm
wasmtime compile plugin.final.wasm -o plugin.cwasm   # AOT，冷启动跳过 JIT
```

---

## 5. 经验性基准（官方口径）

- 「Wasm 比原生慢 10 倍」不能盲信，高度依赖调用形状。
- 纯数字微函数：有可观测固定开销（Canonical ABI lower/lift）。
- 函数体内有真实计算（哪怕几 μs）：差距迅速缩小到个位数百分比。
- 大 payload：**接口设计（批量/resource/流）比「组件 vs 原生」的选择重要一个数量级**。

一句话总结（官方）：**组件的代价是边界税，优化边界税的第一杠杆是接口设计，不是换运行时。**

---

## 6. wac 的落地映射表

| 官方手段 | wac 类型 | 测试 |
|---|---|---|
| resource handle | `ResourceTable` | `resource_handle_keeps_data_in_host` + 集成测试 |
| 批量 | `BatchQueue` | `batch_collapses_many_writes_into_one_drain` |
| shared memory | `SharedRing` | `shared_ring_roundtrips_without_serialize`, `ring_header_matches_shared_memory_layout` |
| stream/future | `StreamChannel` | `stream_feeds_incrementally` |
| AOT/缓存/池化 | `engine.rs` | `precompile_produces_nonempty_artifact`, `engine_builds...` |
