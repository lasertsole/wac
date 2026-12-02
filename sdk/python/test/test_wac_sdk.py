"""unittest for the Python wac Flat ABI SDK.

Run from the repository root:

    python3 -m unittest discover -s sdk/python/test

The mock host records the raw (ptr, len) arguments, so assertions decode the
bytes actually written into the bytearray memory. That catches UTF-8 mistakes
instead of merely checking that a call happened.
"""

import os
import sys
import unittest

# `unittest discover -s sdk/python/test` puts the start dir (not sdk/python)
# on sys.path, so make the package importable explicitly.
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from wac_sdk import Handle, MemoryView, Wac  # noqa: E402
from wac_sdk.sdk import SCRATCH_BASE  # noqa: E402


class MockHostImports:
    """Records all 13 Flat ABI calls and writes read payloads into memory."""

    def __init__(self, memory, returns=None, read_payload=b""):
        self.memory = memory
        self.calls = []
        self.returns = dict(returns or {})
        self.read_payload = read_payload

    def _call(self, name, args, default=0):
        self.calls.append((name, args))
        return self.returns.get(name, default)

    def args_for(self, name):
        return [args for called, args in self.calls if called == name]

    # --- diagnostics ----------------------------------------------------
    def log(self, ptr, length):
        return self._call("log", (ptr, length), None)

    # --- zero-copy resources --------------------------------------------
    def resource_new(self, ptr, length):
        return self._call("resource_new", (ptr, length))

    def resource_len(self, handle):
        return self._call("resource_len", (handle,))

    def resource_read(self, handle, out_ptr):
        result = self._call("resource_read", (handle, out_ptr))
        payload = self.read_payload
        self.memory[out_ptr : out_ptr + len(payload)] = payload
        return result

    def resource_drop(self, handle):
        return self._call("resource_drop", (handle,))

    # --- shared ring ----------------------------------------------------
    def ring_write(self, ptr, length):
        return self._call("ring_write", (ptr, length))

    def ring_read(self, out_ptr, max_length):
        result = self._call("ring_read", (out_ptr, max_length))
        payload = self.read_payload[:max_length]
        self.memory[out_ptr : out_ptr + len(payload)] = payload
        return result

    # --- services and events --------------------------------------------
    def provide(self, name_ptr, name_len, export_ptr, export_len):
        return self._call("provide", (name_ptr, name_len, export_ptr, export_len))

    def get(self, name_ptr, name_len):
        return self._call("get", (name_ptr, name_len))

    def call(self, service, arg):
        return self._call("call", (service, arg))

    def effect(self, export_ptr, export_len):
        return self._call("effect", (export_ptr, export_len))

    def on(self, event_ptr, event_len, handler_ptr, handler_len):
        return self._call("on", (event_ptr, event_len, handler_ptr, handler_len))

    def emit(self, event_ptr, event_len, arg):
        return self._call("emit", (event_ptr, event_len, arg), None)


class WacSdkTests(unittest.TestCase):
    def setUp(self):
        self.memory = bytearray(8192)
        self.payload = "回显数据".encode("utf-8")
        self.host = MockHostImports(
            self.memory,
            returns={
                "provide": 42,
                "get": 7,
                "call": 11,
                "effect": 0,
                "on": 0,
                "resource_new": 5,
                "resource_len": 12,
                "resource_read": len(self.payload),
                "resource_drop": 1,
                "ring_write": 9,
                "ring_read": len(self.payload),
            },
            read_payload=self.payload,
        )
        self.wac = Wac(self.host, self.memory)

    def assert_encoded(self, ptr, length, text):
        expected = text.encode("utf-8")
        self.assertEqual(length, len(expected))
        self.assertEqual(bytes(self.memory[ptr : ptr + length]), expected)

    # --- 1. log ---------------------------------------------------------
    def test_log_encodes_chinese_utf8(self):
        self.assertIsNone(self.wac.log("中文日志"))
        ptr, length = self.host.args_for("log")[0]
        self.assert_encoded(ptr, length, "中文日志")

    # --- 2. provide -----------------------------------------------------
    def test_provide_encodes_both_names_and_returns_handle(self):
        handle = self.wac.provide("工具", "echo_fn")
        name_ptr, name_len, export_ptr, export_len = self.host.args_for("provide")[0]
        self.assert_encoded(name_ptr, name_len, "工具")
        self.assert_encoded(export_ptr, export_len, "echo_fn")
        self.assertEqual(handle, 42)

    # --- 3. get / 4. call -----------------------------------------------
    def test_get_and_call(self):
        service = self.wac.get("回声服务")
        result = self.wac.call(service, 9)
        ptr, length = self.host.args_for("get")[0]
        self.assert_encoded(ptr, length, "回声服务")
        self.assertEqual(self.host.args_for("call")[0], (7, 9))
        self.assertEqual(service, 7)
        self.assertEqual(result, 11)

    # --- 5. effect / 6. on / 7. emit ------------------------------------
    def test_effect_on_emit(self):
        self.assertEqual(self.wac.effect("清理"), 0)
        ptr, length = self.host.args_for("effect")[0]
        self.assert_encoded(ptr, length, "清理")

        self.assertEqual(self.wac.on("回合", "处理器"), 0)
        event_ptr, event_len, handler_ptr, handler_len = self.host.args_for("on")[0]
        self.assert_encoded(event_ptr, event_len, "回合")
        self.assert_encoded(handler_ptr, handler_len, "处理器")

        self.assertIsNone(self.wac.emit("回合", 9))
        event_ptr, event_len, arg = self.host.args_for("emit")[0]
        self.assert_encoded(event_ptr, event_len, "回合")
        self.assertEqual(arg, 9)

    # --- 8. resource_new / 9. resource_len / 10. resource_drop ----------
    def test_resource_new_len_drop(self):
        handle = self.wac.resource_new("中文载荷")
        ptr, length = self.host.args_for("resource_new")[0]
        self.assert_encoded(ptr, length, "中文载荷")
        self.assertEqual(handle, 5)

        self.assertEqual(self.wac.resource_len(handle), 12)
        self.assertEqual(self.host.args_for("resource_len")[0], (5,))

        self.assertEqual(self.wac.resource_drop(handle), 1)
        self.assertEqual(self.host.args_for("resource_drop")[0], (5,))

    # --- 11. resource_read ----------------------------------------------
    def test_resource_read_writes_payload_into_memory(self):
        written = self.wac.resource_read(5, 6000)
        self.assertEqual(self.host.args_for("resource_read")[0], (5, 6000))
        self.assertEqual(written, len(self.payload))
        self.assertEqual(bytes(self.memory[6000 : 6000 + len(self.payload)]), self.payload)

    # --- 12. ring_write / 13. ring_read ---------------------------------
    def test_ring_write_and_read(self):
        written = self.wac.ring_write("环形缓冲")
        ptr, length = self.host.args_for("ring_write")[0]
        self.assert_encoded(ptr, length, "环形缓冲")
        self.assertEqual(written, 9)

        read = self.wac.ring_read(7000, 64)
        self.assertEqual(self.host.args_for("ring_read")[0], (7000, 64))
        self.assertEqual(read, len(self.payload))
        self.assertEqual(bytes(self.memory[7000 : 7000 + len(self.payload)]), self.payload)

    # --- MemoryView -----------------------------------------------------
    def test_memory_view_write_read_grow(self):
        view = MemoryView(bytearray(64))
        self.assertEqual(view.write_bytes(8, "中".encode("utf-8")), 3)
        self.assertEqual(view.read_bytes(8, 3), "中".encode("utf-8"))
        self.assertEqual(view.grow(1), 0)
        self.assertEqual(len(view), 64 + 65536)
        self.assertEqual(view.read_bytes(8, 3), "中".encode("utf-8"))
        with self.assertRaises(ValueError):
            view.read_bytes(len(view) - 1, 5)

    def test_memory_view_over_memoryview_can_grow(self):
        backing = bytearray(16)
        view = MemoryView(memoryview(backing))
        view.write_bytes(0, b"abc")
        self.assertEqual(view.read_bytes(0, 3), b"abc")
        self.assertEqual(view.grow(1), 0)
        self.assertEqual(len(view), 16 + 65536)
        self.assertEqual(view.read_bytes(0, 3), b"abc")

    # --- construction ---------------------------------------------------
    def test_mapping_imports_and_no_global_singleton(self):
        self.assertIs(Handle, int)
        other = Wac({"wac": self.host}, self.memory)
        other.log("映射形式")
        ptr, length = self.host.args_for("log")[0]
        self.assert_encoded(ptr, length, "映射形式")

        first = Wac(self.host, bytearray(4096))
        second = Wac(self.host, bytearray(4096))
        self.assertIsNot(first, second)
        first._cursor = 2048
        self.assertEqual(second._cursor, SCRATCH_BASE)

    def test_missing_import_is_rejected(self):
        class Incomplete:
            pass

        with self.assertRaises(TypeError):
            Wac(Incomplete(), self.memory)


if __name__ == "__main__":
    unittest.main()
