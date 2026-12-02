// wac Flat ABI JavaScript SDK type declarations.
// The runtime import module name is always "wac" (see sdk/ABI.md).

/** The only legal import module name in the current wac runtime. */
export const IMPORT_MODULE_NAME: 'wac';

/**
 * The `wac` namespace injected into a guest module instance.
 * String arguments are (ptr, len) pairs into the guest linear memory.
 */
export interface HostImports {
  log(ptr: number, len: number): void;
  resource_new(ptr: number, len: number): number;
  resource_len(handle: number): number;
  resource_read(handle: number, out_ptr: number): number;
  resource_drop(handle: number): number;
  ring_write(ptr: number, len: number): number;
  ring_read(out_ptr: number, max: number): number;
  provide(
    name_ptr: number,
    name_len: number,
    export_ptr: number,
    export_len: number,
  ): number;
  get(name_ptr: number, name_len: number): number;
  call(service: number, arg: number): number;
  effect(export_ptr: number, export_len: number): number;
  on(
    event_ptr: number,
    event_len: number,
    handler_ptr: number,
    handler_len: number,
  ): number;
  emit(event_ptr: number, event_len: number, arg: number): void;
}

/** A guest linear memory. Compatible with WebAssembly.Memory. */
export interface WacMemory {
  readonly buffer: ArrayBuffer | SharedArrayBuffer;
  grow(pages: number): number;
}

/**
 * Flat ABI integer handle: a resource, service or call result.
 * 0 denotes failure or an absent service.
 */
export type Handle = number;

/** A UTF-8 string encoded into linear memory. */
export interface PtrLen {
  ptr: number;
  len: number;
}

/** High-level API exposed by createWac. */
export interface Wac {
  /** Write a diagnostic message. Equivalent to ctx.logger.info. */
  log(message: string): void;

  /** Register an exported function as a named service. Returns a service handle. */
  provide(name: string, exportFn: string): Handle;

  /** Resolve a named service. Returns 0 when it is not ready. */
  get(name: string): Handle;

  /** Call a provider's exported function with an argument handle. */
  call(service: Handle, arg: Handle): Handle;

  /** Register a cleanup export, called in reverse order on unload. Returns 0. */
  effect(exportFn: string): Handle;

  /** Register an event handler export. Returns 0. */
  on(event: string, handler: string): Handle;

  /** Emit an event with a payload handle. */
  emit(event: string, arg: Handle): void;

  /** Wrap a UTF-8 string as a host resource handle. */
  resourceNew(text: string): Handle;

  /** Byte length of a resource payload. */
  resourceLen(handle: Handle): number;

  /** Copy a resource payload into linear memory at outPtr; returns bytes written. */
  resourceRead(handle: Handle, outPtr: number): number;

  /** Release a resource handle; returns 0 on failure. */
  resourceDrop(handle: Handle): number;

  /** Write bytes to the shared ring buffer; returns bytes written. */
  ringWrite(data: string): number;

  /** Read up to max bytes from the ring into outPtr; returns bytes read. */
  ringRead(outPtr: number, max: number): number;
}

/**
 * Build the wac API from a `wac` imports namespace and a guest memory.
 * Also accepts an object shaped like `{ wac: HostImports }`.
 */
export function createWac(
  hostImports: HostImports | { readonly wac: HostImports },
  memory: WacMemory,
): Wac;
