"""High-level wac API over the current Flat ABI (see sdk/ABI.md).

Each ``Wac`` instance owns its own scratch cursor and holds the host imports
and guest memory it was given. There is deliberately no module-level instance
or global state: a componentize-py guest may create one wrapper per instance.

Strings are encoded as UTF-8 into linear memory and passed as ``(ptr, len)``.
Handles are plain integers and ``0`` means failure / not found.
"""

from collections.abc import Mapping

from .host import IMPORT_MODULE_NAME, Handle, MemoryView

# The 13 host functions injected from the "wac" import module.
REQUIRED_IMPORTS = (
    "log",
    "resource_new",
    "resource_len",
    "resource_read",
    "resource_drop",
    "ring_write",
    "ring_read",
    "provide",
    "get",
    "call",
    "effect",
    "on",
    "emit",
)

# Start of the scratch area used for (ptr, len) arguments. In a real guest
# built by componentize-py this should be a region reserved by the generated
# glue rather than the module's own stack or heap.
SCRATCH_BASE = 1024


def _resolve_imports(hostImports):
    """Normalize hostImports into {name: callable} for the 13 ABI functions."""
    namespace = hostImports
    if isinstance(hostImports, Mapping) and IMPORT_MODULE_NAME in hostImports:
        namespace = hostImports[IMPORT_MODULE_NAME]

    resolved = {}
    for name in REQUIRED_IMPORTS:
        if isinstance(namespace, Mapping):
            if name not in namespace:
                raise TypeError(f"missing wac import: {name}")
            func = namespace[name]
        else:
            if not hasattr(namespace, name):
                raise TypeError(f"missing wac import: {name}")
            func = getattr(namespace, name)
        if not callable(func):
            raise TypeError(f"wac import is not callable: {name}")
        resolved[name] = func
    return resolved


def _to_bytes(value):
    """Encode a str as UTF-8, or pass through bytes-like data unchanged."""
    if isinstance(value, str):
        return value.encode("utf-8")
    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    raise TypeError("expected str or bytes-like data")


class Wac:
    """The 13 high-level wac operations bound to one imports namespace/memory.

    Args:
        hostImports: an object with the 13 host functions, a mapping keyed by
            their names, or a mapping of the form {"wac": namespace}.
        memory: a MemoryView, bytearray, or memoryview for the guest memory.
    """

    def __init__(self, hostImports, memory):
        self._imports = _resolve_imports(hostImports)
        self.memory = memory if isinstance(memory, MemoryView) else MemoryView(memory)
        self._cursor = SCRATCH_BASE

    def _write_string(self, value):
        """Write a string/bytes-like into scratch memory; return (ptr, len)."""
        data = _to_bytes(value)
        length = len(data)
        # Even an empty string needs a valid in-bounds pointer.
        self._ensure_capacity(max(length, 1))
        ptr = self._cursor
        if length:
            self.memory.write_bytes(ptr, data)
        self._cursor = (ptr + length + 3) & ~3
        return ptr, length

    def _ensure_capacity(self, byte_length):
        needed = self._cursor + byte_length
        current = len(self.memory)
        if needed > current:
            pages = (needed - current + self.memory.PAGE_SIZE - 1) // self.memory.PAGE_SIZE
            self.memory.grow(pages)

    # --- diagnostics ----------------------------------------------------
    def log(self, message):
        ptr, length = self._write_string(message)
        self._imports["log"](ptr, length)

    # --- service registration and lookup --------------------------------
    def provide(self, name, export_fn):
        name_ptr, name_len = self._write_string(name)
        export_ptr, export_len = self._write_string(export_fn)
        return self._imports["provide"](name_ptr, name_len, export_ptr, export_len)

    def get(self, name):
        ptr, length = self._write_string(name)
        return self._imports["get"](ptr, length)

    def call(self, service: Handle, arg: Handle) -> Handle:
        return self._imports["call"](service, arg)

    def effect(self, export_fn):
        ptr, length = self._write_string(export_fn)
        return self._imports["effect"](ptr, length)

    def on(self, event, handler):
        event_ptr, event_len = self._write_string(event)
        handler_ptr, handler_len = self._write_string(handler)
        return self._imports["on"](event_ptr, event_len, handler_ptr, handler_len)

    def emit(self, event, arg: Handle):
        ptr, length = self._write_string(event)
        self._imports["emit"](ptr, length, arg)

    # --- zero-copy resources --------------------------------------------
    def resource_new(self, data) -> Handle:
        ptr, length = self._write_string(data)
        return self._imports["resource_new"](ptr, length)

    def resource_len(self, handle: Handle) -> int:
        return self._imports["resource_len"](handle)

    def resource_read(self, handle: Handle, out_ptr: int) -> int:
        return self._imports["resource_read"](handle, out_ptr)

    def resource_drop(self, handle: Handle) -> int:
        return self._imports["resource_drop"](handle)

    # --- shared ring ----------------------------------------------------
    def ring_write(self, data) -> int:
        ptr, length = self._write_string(data)
        return self._imports["ring_write"](ptr, length)

    def ring_read(self, out_ptr: int, max_length: int) -> int:
        return self._imports["ring_read"](out_ptr, max_length)
