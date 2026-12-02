# WIT 契约与多语言绑定生成

`cordis.wit` 定义 **Component Model 目标契约**：

- `import host`：插件调用的宿主能力（service/payload/event/batch/stream/resource）
- `export plugin`：插件实现的 `meta()` / `apply()` / `dispose()`
- `world wasm-plugin`：完整组件接口

当前 `wac-host` 实例化的是 core wasm module，运行时真相源是 [`sdk/ABI.md`](../sdk/ABI.md)。
`wit/cordis.wit` 生成的绑定保存在 `sdk/*/generated/`，作为前向兼容预览；
要让这些组件被当前 host 加载，需要 Component Model host 或 Flat ABI 适配层。

## 已验证的绑定生成命令

本仓库使用 `wit-bindgen-cli 0.46.0`。安装命令：
`cargo install wit-bindgen-cli --version 0.46.0`。
本地调试时也可把二进制放到已 gitignore 的 `.tools/wit-bindgen`：

```bash
.tools/wit-bindgen rust wit --out-dir sdk/rust/src/generated --world wasm-plugin
.tools/wit-bindgen c   wit --out-dir sdk/c/src/generated
.tools/wit-bindgen cpp wit --out-dir sdk/cpp/src/generated
.tools/wit-bindgen csharp --runtime native-aot --generate-stub wit --out-dir sdk/csharp/src/generated
```

`wit-bindgen-cli 0.46.0` in-tree 后端：

| 后端 | 状态 |
|---|---|
| `rust` | 可用 |
| `c` / `cpp` | 可用 |
| `csharp` | 可用 |
| `moonbit` | 可用 |
| `tiny-go` | deprecated，不推荐 |
| `go` | 不在 in-tree；使用 `go install go.bytecodealliance.org/cmd/wit-bindgen-go@...` |
| `python` | 不在 in-tree；使用 `componentize-py` |
| `js / ts` | 不在 in-tree；使用 `jco` / `componentize-js` |
| `java` | 官方 TeaVM 后端已移除；走 TeaVM-WASI / JNI 桥 |

## 其它语言的组件化命令（需相应工具链）

```bash
# Go（独立工具）
go install go.bytecodealliance.org/cmd/wit-bindgen-go@latest
wit-bindgen-go generate wit

# Python
componentize-py -d wit -w wasm-plugin componentize app -o plugin.wasm

# JavaScript / TypeScript
npx jco wit wit/cordis.wit
npx jco componentize app.mjs -w wit/cordis.wit -o plugin.wasm
```

## 当前可运行 SDK

所有主流语言的 Flat ABI SDK 都在 `sdk/` 下，并有统一测试入口：

```bash
bash scripts/test-sdks.sh all
```

各语言的具体构建/测试步骤见 `sdk/<lang>/README.md`。
