"""Flat ABI host contract for the current wac runtime.

The host injects 13 functions from the single import module named ``wac``
(the only legal name; see ``sdk/ABI.md``). Across the boundary only integers
cross: UTF-8 strings live in the guest's linear memory and are passed as
``(ptr, len)`` pairs, while resources/services are opaque integer handles.
Handle ``0`` means failure or an absent service.

This module contains only type-level contract definitions and the linear
memory wrapper; it performs no imports at module load time and defines no
global singleton, so it is safe to use inside a componentize-py guest.
"""

from typing import Protocol

# The only import module name accepted by wac-host.
IMPORT_MODULE_NAME = "wac"

#: An opaque i32 handle. 0 means failure / not found.
Handle = int

# A WebAssembly page is 64 KiB.
PAGE_SIZE = 64 * 1024


class HostImports(Protocol):
    """The 13 host functions injected under the ``wac`` import module.

    Implementations may be a plain object with these attributes, a mapping
    keyed by these names, or a mapping of the form ``{"wac": namespace}``.
    ``Wac`` accepts all three shapes; see ``wac_sdk/sdk.py``.
    """

    def log(self, ptr: int, length: int) -> None:
        """Write a UTF-8 diagnostic message read from guest memory."""
        ...

    def resource_new(self, ptr: int, length: int) -> Handle:
        """Wrap UTF-8 bytes at (ptr, length) into a resource handle."""
        ...

    def resource_len(self, handle: Handle) -> int:
        """Return the payload byte length of a resource."""
        ...

    def resource_read(self, handle: Handle, out_ptr: int) -> int:
        """Copy a resource payload into guest memory at out_ptr."""
        ...

    def resource_drop(self, handle: Handle) -> int:
        """Release a resource handle."""
        ...

    def ring_write(self, ptr: int, length: int) -> int:
        """Write bytes from guest memory into the shared ring."""
        ...

    def ring_read(self, out_ptr: int, max_length: int) -> int:
        """Read up to max_length bytes from the ring into guest memory."""
        ...

    def provide(
        self,
        name_ptr: int,
        name_len: int,
        export_ptr: int,
        export_len: int,
    ) -> Handle:
        """Register a plugin export as a callable service."""
        ...

    def get(self, name_ptr: int, name_len: int) -> Handle:
        """Resolve a service by name; 0 when not ready."""
        ...

    def call(self, service: Handle, arg: Handle) -> Handle:
        """Call a provider export and return a result handle."""
        ...

    def effect(self, export_ptr: int, export_len: int) -> int:
        """Register a cleanup export invoked on unload."""
        ...

    def on(
        self,
        event_ptr: int,
        event_len: int,
        handler_ptr: int,
        handler_len: int,
    ) -> int:
        """Register an event handler export."""
        ...

    def emit(self, event_ptr: int, event_len: int, arg: Handle) -> None:
        """Publish a payload handle on the event bus."""
        ...


class MemoryView:
    """A small wrapper over the guest linear memory used by the Flat ABI.

    Wraps a ``bytearray`` or a ``memoryview``. ``write_bytes`` and
    ``read_bytes`` take byte offsets into that buffer; ``grow`` appends zeroed
    WebAssembly pages (64 KiB each) and returns the page count before growth,
    mirroring ``WebAssembly.Memory.grow``.
    """

    PAGE_SIZE = PAGE_SIZE

    def __init__(self, buffer):
        if isinstance(buffer, MemoryView):
            buffer = buffer.buffer
        if not isinstance(buffer, (bytearray, memoryview)):
            raise TypeError("memory must be a bytearray or memoryview")
        self._buffer = buffer

    @property
    def buffer(self):
        """The underlying buffer object."""
        return self._buffer

    def __len__(self) -> int:
        return len(self._buffer)

    def write_bytes(self, ptr: int, data) -> int:
        """Write data at byte offset ptr; return the number of bytes written."""
        payload = bytes(data)
        with memoryview(self._buffer) as view:
            self._check_range(ptr, len(payload), len(view))
            view[ptr : ptr + len(payload)] = payload
        return len(payload)

    def read_bytes(self, ptr: int, length: int) -> bytes:
        """Read length bytes at byte offset ptr."""
        with memoryview(self._buffer) as view:
            self._check_range(ptr, length, len(view))
            return bytes(view[ptr : ptr + length])

    def grow(self, pages: int) -> int:
        """Append pages zeroed pages; return the previous page count."""
        if pages < 0:
            raise ValueError("pages must be non-negative")
        previous = len(self._buffer) // self.PAGE_SIZE
        if pages == 0:
            return previous
        delta = pages * self.PAGE_SIZE
        zeros = bytes(delta)
        target = self._resizable_target()
        try:
            target.extend(zeros)
        except BufferError:
            # A caller-held memoryview exports the bytearray and blocks an
            # in-place resize. Detach into a fresh bytearray so growth still
            # works (the caller's original view will not see the new pages).
            detached = bytearray(bytes(self._buffer))
            detached.extend(zeros)
            self._buffer = detached
        return previous

    @staticmethod
    def _check_range(ptr: int, length: int, size: int) -> None:
        if ptr < 0 or length < 0 or ptr + length > size:
            raise ValueError(f"memory range out of bounds: ({ptr}, {length})")

    def _resizable_target(self) -> bytearray:
        obj = self._buffer
        while isinstance(obj, memoryview):
            obj = obj.obj
        if not isinstance(obj, bytearray):
            raise TypeError("underlying memoryview is not resizable")
        return obj
