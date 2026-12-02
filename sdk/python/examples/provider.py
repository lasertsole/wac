"""示例 wac provider 插件（componentize-py 路径）。

重要前提：当前 wac-host 实例化的是 core wasm module，而不是 Component Model
组件。真正的线格式是 sdk/ABI.md 定义的 Flat ABI：13 个 host 函数从唯一模块名
`wac` 注入，guest 导出 `memory`、`apply`、可选的 `dispose`，以及 provider /
event handler / cleanup 函数。

componentize-py 从 wit/cordis.wit 生成的是 Component Model 组件，其导入导出
形状与 Flat ABI 不同，**不能直接**交给当前 host。需要一个适配层（core wasm
shim 或 wasm-tools 适配器）负责：

  1. 从宿主链接器拿到 `wac` 命名空间下的 13 个函数；
  2. 把它们包装成下面 `create_plugin(host_imports, memory)` 需要的对象；
  3. 把返回的函数绑定为 core wasm 的 `apply` / `dispose` / `echo_fn` 等导出；
  4. 导出 `memory`，让所有 (ptr, len) 参数指向同一块线性内存。

本文件只演示 Python 侧的写法；它不是可以直接运行的 wasm 导出。

host imports 的定义方式：适配层可以用任意对象承载 13 个函数，只要属性名与
wac_sdk.host.HostImports 协议一致，例如 `{"wac": namespace}` 或一个带
`log` / `provide` / ... 方法的对象。`Wac` 只使用显式传入的 imports，绝不读取
全局变量。
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from wac_sdk import HostImports, Wac  # noqa: E402

# 宿主写回 payload 的缓冲区。在真实 guest 中，这必须是生成胶水保留的区域，
# 不能与 Wac 自身的 scratch 区（从偏移 1024 起）重叠。
READ_BUFFER = 8192


def create_plugin(host_imports: HostImports, memory, wac_factory=Wac):
    """构造应被导出到 core wasm 的函数集合。

    Args:
        host_imports: 从 `wac` import 模块注入的 13 个函数，形状满足
            wac_sdk.host.HostImports。
        memory: bytearray / memoryview / MemoryView，即 guest 导出的内存。
        wac_factory: 便于测试注入；运行时使用默认的 Wac 类。

    Returns:
        含 apply / dispose / echo_fn / cleanup 的字典。适配层把这些函数
        绑定到对应的 core wasm 导出名。
    """
    wac = wac_factory(host_imports, memory)

    # Export: apply() -> i32. 0 表示成功。
    def apply():
        wac.log("provider: applying")
        service = wac.provide("echo", "echo_fn")
        if service == 0:
            return 1  # 例如服务名重复
        wac.effect("cleanup")
        return 0

    # Export: dispose() -> i32.
    def dispose():
        wac.log("provider: disposed")
        return 0

    # Provider export: (arg_handle: i32) -> i32.
    # 由 apply() 中的 provide("echo", "echo_fn") 注册；其它插件通过
    # wac.call(wac.get("echo"), wac.resource_new(payload)) 调用它。
    def echo_fn(arg_handle):
        length = wac.resource_len(arg_handle)
        if length == 0:
            return wac.resource_new("echo:")
        wac.resource_read(arg_handle, READ_BUFFER)
        payload = wac.memory.read_bytes(READ_BUFFER, length).decode("utf-8")
        return wac.resource_new("echo:" + payload)

    # Cleanup export: () -> void. 由 effect("cleanup") 注册，卸载时调用。
    def cleanup():
        wac.log("provider: cleanup")

    return {
        "apply": apply,
        "dispose": dispose,
        "echo_fn": echo_fn,
        "cleanup": cleanup,
    }


__all__ = ["create_plugin"]
