# wac Java SDK

这是当前运行时的 Java SDK（Java 侧接口与测试），不是由 WIT 生成的绑定。开始前请先读 `sdk/ABI.md`。

## 三个必须知道的事实

1. **官方 wit-bindgen 已移除 Java 后端。** 因此没有官方工具可以从 `wit/cordis.wit` 直接生成 Java 绑定；不要依赖"生成绑定"这条路对接现有运行时。
2. **当前 host 的真相源是 `sdk/ABI.md` 的 Flat ABI，不是 `wit/cordis.wit` 生成绑定。** `cordis.wit` 描述的是 Component Model 目标契约；当前 `wac-host` 实例化的是 core wasm module。13 个导入函数全部挂在模块名 `wac` 下，跨边界只传 `i32` 句柄或 UTF-8 字节的 `(ptr, len)`，句柄 `0` 表示失败/未就绪。
3. **可运行路径是 TeaVM-WASI 或 JNI 桥**，由桥把 `WacHost.Host` 的实现映射到 `wac` 导入。本目录提供接口、高层 API、测试和一份 experimental 桥接骨架；**没有声称已经端到端跑通**（没有在本仓库验证 Java 编译产物可被 `wac-host` 实例化）。

## 目录

- `src/main/java/io/github/lasertsole/wac/sdk/WacHost.java`：`Host` 接口（13 个 Flat ABI 方法）与 `setHost`/`host` 注入点。
- `src/main/java/io/github/lasertsole/wac/sdk/Wac.java`：高层 API，字符串按 UTF-8 编码后交给 `WacHost.host()`。
- `src/main/java/io/github/lasertsole/wac/sdk/Plugin.java`：可选插件基类；`meta()` 是对齐 WIT 的静态声明，当前 host 的 spec 来自 manifest。
- `src/test/java/io/github/lasertsole/wac/sdk/WacTest.java`：无 JUnit 依赖的断言测试，使用 `RecordingHost` 实现全部 13 个方法。
- `examples/ProviderPlugin.java`：示例插件，`apply()` 调用 `Wac.provide("echo", "echoFn")`。
- `test/run.sh`：检测工具链并运行 native 测试；本机无 `javac` 时输出 `SKIP javac not found` 并以 0 退出。GitHub Actions 的 setup-java 会提供 `javac`。
- `bridge/teavm/WacTeaVMHost.java`：experimental 骨架，不参与 `test/run.sh` 编译。

## Flat ABI 映射

| Host 方法 | `wac` 导入 | Java 侧类型 |
|---|---|---|
| `log(byte[])` | `log(ptr, len) -> void` | UTF-8 字节 |
| `resourceNew(byte[]) -> int` | `resource_new(ptr, len) -> i32` | 返回句柄 |
| `resourceLen(int) -> int` | `resource_len(handle) -> i32` | 字节长度 |
| `resourceRead(int, byte[]) -> int` | `resource_read(handle, out_ptr) -> i32` | 写入 `out` |
| `resourceDrop(int) -> int` | `resource_drop(handle) -> i32` | 释放句柄 |
| `ringWrite(byte[]) -> int` | `ring_write(ptr, len) -> i32` | 写入共享环 |
| `ringRead(byte[], int) -> int` | `ring_read(out_ptr, max) -> i32` | 写入 `out` |
| `provide(byte[], byte[]) -> int` | `provide(name_ptr, name_len, fn_ptr, fn_len) -> i32` | 服务句柄 |
| `get(byte[]) -> int` | `get(name_ptr, name_len) -> i32` | `0` 表示未就绪 |
| `call(int, int) -> int` | `call(service, arg) -> i32` | 结果句柄 |
| `effect(byte[]) -> int` | `effect(fn_ptr, fn_len) -> i32` | cleanup 注册 |
| `on(byte[], byte[]) -> int` | `on(event_ptr, event_len, fn_ptr, fn_len) -> i32` | 处理器注册 |
| `emit(byte[], int)` | `emit(event_ptr, event_len, arg) -> void` | 发出 payload 句柄 |

`Wac` 的高层写法：

```java
Wac.log("hello");
int h = Wac.resourceNew("ping");
int svc = Wac.provide("echo", "echoFn");
int found = Wac.get("echo");
int result = Wac.call(found, h);
Wac.emit("turn", result);
```

## 桥接路径（TeaVM-WASI / JNI）

真正生成 wasm 时，需要一个实现 `WacHost.Host` 的桥，把每个方法映射到模块 `wac` 的导入。TeaVM 侧用 `org.teavm.interop.Import` 声明 native 方法，例如（真实 TeaVM 写法示意）：

```java
import org.teavm.interop.Import;

final class WacTeaVMHost implements WacHost.Host {
    @Import(module = "wac", name = "provide")
    private static native int provideNative(
            int namePtr, int nameLen, int exportPtr, int exportLen);

    @Override
    public int provide(byte[] name, byte[] exportName) {
        // 桥负责把 byte[] 放进线性内存并换算 (ptr, len)，再调用 provideNative。
        return 0;
    }
    // 其余 12 个方法同理。
}
```

JNI 路径下，Java 侧同样实现 `Host`，由 native 端通过宿主嵌入 API 调用注册在 `wac` 模块下的函数；JNI 本身没有"模块名"，模块名由 wasmtime linker 决定。

限制与未验证项：

- `byte[]` 到线性内存 `(ptr, len)` 的换算依赖具体 TeaVM/JNI 运行时 API；`bridge/teavm/WacTeaVMHost.java` 只是 experimental 声明骨架，未实现内存搬运，也未参与编译。
- 桥还必须导出 `memory`、`apply`、`dispose`，以及 `provide`/`on`/`effect` 引用的导出函数；这些不在本 SDK 的 Java 代码里。
- `Plugin.meta()` 不参与当前 host 的插件加载；spec 来自 manifest。
- 本目录的测试只替换 `WacHost.Host` 验证 Java 侧编解码与返回值，不等价于 wasm 导入解析或端到端运行。

## 测试

```sh
cd sdk/java
./test/run.sh
```

本机没有 `javac` 时脚本输出 `SKIP javac not found` 并以 0 退出；有工具链时编译 `src/main` + `src/test` + `examples` 到 `build/classes`，再运行 `WacTest`。GitHub Actions 用 setup-java 提供 `javac` 后执行同一脚本。
