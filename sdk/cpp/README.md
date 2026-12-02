# wac C++ SDK（Flat ABI）

## 与运行时真相源对齐

当前 `wac-host` 实例化的是 **core wasm module**，运行时真相源是 `sdk/ABI.md`
定义的 **Flat ABI**，不是 Component Model：

- 导入模块名必须是 `wac`。C 头文件中的 `WAC_IMPORT` 在 wasm 目标下展开为
  `__attribute__((import_module("wac")))`，并用 `import_name("...")` 指定
  导入函数名。
- 跨边界只传 `u32` 句柄或 UTF-8 `(ptr, len)`；句柄 `0` 表示失败或未找到。
- 插件导出 `memory`、`apply`（`() -> i32`），可选 `dispose`、provider
  (`(u32) -> u32`) 等。

本目录的文件：

| 路径 | 作用 |
| --- | --- |
| `include/wac_sdk.hpp` | `std::string_view` 参数、RAII `Resource`/`ServiceHandle`、`Wac` 静态 API |
| `src/wac_sdk.cpp` | 包装层实现，调用 C SDK 的 `extern "C"` 函数 |
| `test/test_wac_sdk.cpp` | 复用 `wac` 导入的 mock，断言 C++ 高层行为 |
| `examples/provider.cpp` | C++ 示例插件，导出 `apply`/`dispose`/`echo_fn` |
| `src/generated/` | Component Model 预览绑定，见文末说明 |

实现选择：`wac_sdk.cpp` **链接 C SDK 源文件**（编译 `../c/src/wac_sdk.c` 为
对象后由 `g++` 链接），而不是把 `.c` 直接 `#include` 进 C++ 翻译单元。

## native 测试（只需 gcc/g++）

在仓库根目录执行：

```sh
sh sdk/cpp/test/run.sh
```

脚本先用 `gcc -std=c11 -Wall -Wextra -Werror` 编译 C SDK 对象，再用
`g++ -std=c++17 -Wall -Wextra -Werror` 编译 C++ 包装层与测试并链接，
真实运行 mock host 测试。逐项输出 `PASS`，最后输出
`ALL C++ SDK TESTS PASSED` 与 `[C++ SDK] RESULT: PASS`；失败输出 `FAIL`。

## C++ API 概览

- 所有字符串参数用 `std::string_view`，内部转成 UTF-8 `(ptr, len)`。
- `wac::Resource` 拥有宿主资源句柄：析构时自动 `resource_drop`；支持移动、
  `release()`（交出所有权）与 `read()`（读出 payload 为 `std::string`）。
- `wac::ServiceHandle` 是非拥有的服务句柄（`provide`/`get` 的返回值）。
- `wac::Wac` 提供静态 API：`log`、`provide`、`get`、`call`、`effect`、
  `on`、`emit`、`resource`、`ring_write`、`ring_read`。

## 构建 wasm 插件

C 示例的 freestanding 构建命令见 `sdk/c/README.md`；C++ 示例由于使用
`std::string`，需要带 C++ 运行时的工具链（例如 `clang++` + libc++），
本机仅安装 gcc/g++，因此 wasm 构建未在本地执行。导入模块名依旧由
`WAC_IMPORT` 的 `import_module("wac")` 给出，不需要额外的 `--import-module`
链接参数；实际导出由 `-Wl,--export=...` 完成。

## 关于 src/generated/

`src/generated/` 是由 `wit/cordis.wit` 生成的 **Component Model 预览绑定**，
面向未来组件化路径。当前 `wac-host` 加载 core wasm 模块，**不能** 直接加载
这些 generated 绑定产出的组件。可加载的运行时路径是本 SDK 与 C SDK 共享的
Flat ABI。
