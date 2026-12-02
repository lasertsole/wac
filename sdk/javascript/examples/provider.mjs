// Example wac provider plugin written in JavaScript.
//
// IMPORTANT: a plain .mjs file cannot be handed to wac-host directly. The
// host instantiates a *core wasm module* that exports `memory`, `apply`,
// `dispose`, provider functions, event handlers and cleanup functions (see
// sdk/ABI.md). Use this module as the source consumed by componentize-js / jco
// generated core wasm glue, where the returned functions are wired to those
// exports, or call it directly from a Node host-side test with a mock `wac`
// imports namespace.
//
// The import module name is always `wac`; never reach for globalThis.wac.

import { createWac } from '../src/wac_sdk.mjs';

// Out buffer used by the provider function below. In a real guest this must
// be a region reserved by the generated glue (createWac's own scratch area
// starts at 1024 and grows forward).
const READ_BUFFER = 8192;

/**
 * Build the functions the core wasm glue should export.
 *
 * @param {object} hostImports WebAssembly.Instance.imports.wac
 * @param {WebAssembly.Memory} memory The memory exported by the guest module
 */
export function createPlugin(hostImports, memory) {
  const wac = createWac(hostImports, memory);
  const decoder = new TextDecoder();

  // Export: apply() -> i32. 0 means success.
  function apply() {
    wac.log('provider: applying');

    const service = wac.provide('tools', 'echo_fn');
    if (service === 0) {
      return 1; // e.g. duplicate service
    }

    wac.on('turn', 'on_turn');
    wac.effect('cleanup');
    return 0;
  }

  // Export: dispose() -> i32.
  function dispose() {
    wac.log('provider: disposed');
    return 0;
  }

  // Provider export: (arg_handle: i32) -> i32.
  // Registered by provide('tools', 'echo_fn'); other plugins reach it through
  // wac.call(wac.get('tools'), wac.resourceNew(payload)).
  function echo_fn(argHandle) {
    const len = wac.resourceLen(argHandle);
    if (len === 0) {
      return wac.resourceNew('echo:');
    }
    wac.resourceRead(argHandle, READ_BUFFER);
    const payload = decoder.decode(
      new Uint8Array(memory.buffer, READ_BUFFER, len),
    );
    return wac.resourceNew(`echo:${payload}`);
  }

  // Event handler export: (arg_handle: i32) -> void.
  function on_turn(argHandle) {
    wac.log(`provider: turn event ${argHandle}`);
  }

  // Cleanup export: () -> void. Registered by effect('cleanup').
  function cleanup() {
    wac.log('provider: cleanup');
  }

  return { apply, dispose, echo_fn, on_turn, cleanup };
}

// Host-side smoke usage (not a wasm export):
//   const memory = new WebAssembly.Memory({ initial: 2 });
//   const { apply, dispose } = createPlugin(instance.imports.wac, memory);
//   if (apply() !== 0) throw new Error('apply failed');
//   dispose();
