// wac Flat ABI JavaScript SDK.
//
// The runtime links the 13 host functions under a single import module named
// `wac` (see sdk/ABI.md). This module never reads or writes `globalThis.wac`;
// the caller passes the imports namespace explicitly.
//
// Only integers cross the boundary: string arguments are encoded as UTF-8
// into the guest linear memory and passed as (ptr, len) pairs. Handles are
// plain numbers, with 0 meaning failure or absent service.

/** The only legal import module name in the current wac runtime. */
export const IMPORT_MODULE_NAME = 'wac';

const REQUIRED_IMPORTS = [
  'log',
  'resource_new',
  'resource_len',
  'resource_read',
  'resource_drop',
  'ring_write',
  'ring_read',
  'provide',
  'get',
  'call',
  'effect',
  'on',
  'emit',
];

const PAGE_SIZE = 64 * 1024;

// Start of the scratch area used for (ptr, len) arguments. In a real guest
// built by componentize-js / jco this should be a region reserved by the
// generated glue rather than the module's own stack or heap.
const SCRATCH_BASE = 1024;

/**
 * Create the high-level wac API over a concrete `wac` imports namespace and
 * a guest linear memory.
 *
 * @param {object} hostImports WebAssembly.Instance.imports.wac (the `wac`
 *   namespace object). An object shaped like `{ wac: namespace }` is also
 *   accepted for convenience.
 * @param {WebAssembly.Memory} memory The memory exported by the guest module.
 * @returns {object} The 13 high-level wac operations.
 */
export function createWac(hostImports, memory) {
  if (memory === null || typeof memory !== 'object' ||
      typeof memory.grow !== 'function' || !memory.buffer) {
    throw new TypeError('createWac requires a WebAssembly.Memory');
  }

  const imports = hostImports && typeof hostImports.wac === 'object'
    ? hostImports.wac
    : hostImports;

  if (imports === null || typeof imports !== 'object') {
    throw new TypeError('createWac requires a `wac` imports namespace object');
  }
  for (const name of REQUIRED_IMPORTS) {
    if (typeof imports[name] !== 'function') {
      throw new TypeError(`missing wac import: ${name}`);
    }
  }

  const encoder = new TextEncoder();
  let cursor = SCRATCH_BASE;

  function ensureCapacity(byteLength) {
    const needed = cursor + byteLength;
    const current = memory.buffer.byteLength;
    if (needed > current) {
      memory.grow(Math.ceil((needed - current) / PAGE_SIZE));
    }
  }

  // Encode a JS string as UTF-8 bytes in linear memory, returning { ptr, len }.
  function writeString(text) {
    const bytes = encoder.encode(text);
    const ptr = cursor;
    ensureCapacity(bytes.length);
    // The buffer may have been detached by grow(), so take a fresh view.
    new Uint8Array(memory.buffer).set(bytes, ptr);
    cursor = ptr + bytes.length;
    cursor = (cursor + 3) & ~3; // 4-byte alignment for the next argument
    return { ptr, len: bytes.length };
  }

  return {
    // --- diagnostics ----------------------------------------------------
    log(message) {
      const s = writeString(message);
      imports.log(s.ptr, s.len);
    },

    // --- service registration and lookup -------------------------------
    provide(name, exportFn) {
      const n = writeString(name);
      const f = writeString(exportFn);
      return imports.provide(n.ptr, n.len, f.ptr, f.len);
    },

    get(name) {
      const n = writeString(name);
      return imports.get(n.ptr, n.len);
    },

    call(service, arg) {
      return imports.call(service, arg);
    },

    effect(exportFn) {
      const f = writeString(exportFn);
      return imports.effect(f.ptr, f.len);
    },

    on(event, handler) {
      const e = writeString(event);
      const h = writeString(handler);
      return imports.on(e.ptr, e.len, h.ptr, h.len);
    },

    emit(event, arg) {
      const e = writeString(event);
      imports.emit(e.ptr, e.len, arg);
    },

    // --- zero-copy resources -------------------------------------------
    resourceNew(text) {
      const s = writeString(text);
      return imports.resource_new(s.ptr, s.len);
    },

    resourceLen(handle) {
      return imports.resource_len(handle);
    },

    resourceRead(handle, outPtr) {
      return imports.resource_read(handle, outPtr);
    },

    resourceDrop(handle) {
      return imports.resource_drop(handle);
    },

    // --- shared ring ----------------------------------------------------
    ringWrite(data) {
      const s = writeString(data);
      return imports.ring_write(s.ptr, s.len);
    },

    ringRead(outPtr, max) {
      return imports.ring_read(outPtr, max);
    },
  };
}
