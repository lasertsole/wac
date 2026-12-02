# wac C SDK（Flat ABI）

## 与运行时真相源对齐

当前 `wac-host` 实例化的是 **core wasm module**，真正被 wasmtime linker 注入、
被 `wac.call` 跨插件桥接的线格式是 `sdk/ABI.md` 定义的 **Flat ABI**：

- 导入模块名必须是 `wac`（见 `WAC_IMPORT` 宏，wasm 目标下展开为
  `__attribute__((import_module("wac")))`）。
- 跨边界只传 `u32` 整数句柄，或 UTF-8 字节的 `(const char*, uint32_t len)`。
- 句柄 `0` 表示失败或未找到。
- 插件必须导出 `memory`、`apply`；可选导出 `dispose`、provider 函数、
  event handler、cleanup。`apply`/`dispose` 的签名是 `() -> i32`，
  provider 是 `(u32) -> u32`。

本目录的文件：

| 路径 | 作用 |
| --- | --- |
| `include/wac_sdk.h` | 高层 API 声明、Flat ABI 导入声明、`WAC_IMPORT`/`WAC_EXPORT` |
| `src/wac_sdk.c` | 高层 API 到 Flat ABI 导入的薄转发层，无第三方依赖 |
| `test/test_wac_sdk.c` | native mock host：定义全部 `wac` 导入并断言行为 |
| `examples/provider.c` | 示例插件，导出 `apply`/`dispose`/`echo_fn` |
| `src/generated/` | Component Model 预览绑定，见文末说明 |

## native 测试（只需 gcc）

在仓库根目录执行：

```sh
sh sdk/c/test/run.sh
```

脚本使用 `gcc -std=c11 -Wall -Wextra -Werror` 编译 `src/wac_sdk.c` 与
`test/test_wac_sdk.c`，把 mock 实现的 `wac` 导入链接进来并真实运行，
逐项输出 `PASS`，最后输出 `ALL C SDK TESTS PASSED` 与 `[C SDK] RESULT: PASS`；
任一断言失败或编译失败都会输出 `FAIL` 并返回非零退出码。

## 构建 wasm 插件

需要 clang（本机测试不需要）。在 `sdk/c/` 下执行：

```sh
clang --target=wasm32-unknown-unknown -O2 \
  -nostdlib \
  -Wl,--no-entry \
  -Wl,--export=memory \
  -Wl,--export=apply \
  -Wl,--export=dispose \
  -Wl,--export=echo_fn \
  -Iinclude \
  src/wac_sdk.c examples/provider.c \
  -o provider.wasm
```

要点：

- 导入模块名由 `WAC_IMPORT` 的 `import_module("wac")` 属性给出；导入函数名由
  `import_name("...")` 属性给出，因此 **不需要** 额外的 `--import-module`
  链接参数。若你的工具链要求显式指定，请按其文档添加对应选项。
- 导出的实际生效由 `-Wl,--export=...` 完成；`WAC_EXPORT` 用于保留符号
  （`used`/默认可见性）。
- 不使用 libc 调用，便于 `-nostdlib` 的 freestanding 构建。

## 关于 src/generated/

`src/generated/` 中的文件由 `wit/cordis.wit` 通过 wit-bindgen 生成，属于
**Component Model 预览绑定**，面向未来组件化构建路径。当前 `wac-host` 加载的是
core wasm 模块，**不能** 直接加载这些 generated 绑定产出的组件。
可加载的运行时路径是本 SDK 实现的 Flat ABI。
