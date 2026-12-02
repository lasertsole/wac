// Flat ABI conformance tests for the JavaScript SDK.
// Runs with plain node: no packages, no network, no real wasm binary.
// Run: node sdk/javascript/test/test.mjs

import assert from 'node:assert/strict';
import { createWac, IMPORT_MODULE_NAME } from '../src/wac_sdk.mjs';

const memory = new WebAssembly.Memory({ initial: 2 });
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function view(ptr, len) {
  return new Uint8Array(memory.buffer, ptr, len);
}

function readText(ptr, len) {
  return decoder.decode(view(ptr, len));
}

function byteLength(text) {
  return encoder.encode(text).length;
}

const state = {
  calls: [],
  resources: new Map(),
  nextHandle: 1,
  ring: new Uint8Array(0),
  provideResult: 11,
  getResult: 9,
  callResult: 55,
};

function record(kind, detail) {
  state.calls.push({ kind, ...detail });
}

function last(kind) {
  const found = state.calls.filter((c) => c.kind === kind).pop();
  assert.ok(found, `expected a call to ${kind}`);
  return found;
}

// Mock host: the `wac` namespace WebAssembly.Instance would expose.
const hostImports = {
  log(ptr, len) {
    record('log', { ptr, len, value: readText(ptr, len) });
  },
  resource_new(ptr, len) {
    const h = state.nextHandle++;
    state.resources.set(h, view(ptr, len).slice());
    record('resource_new', { ptr, len, value: readText(ptr, len) });
    return h;
  },
  resource_len(handle) {
    const data = state.resources.get(handle);
    return data ? data.length : 0;
  },
  resource_read(handle, outPtr) {
    const data = state.resources.get(handle);
    if (!data) return 0;
    new Uint8Array(memory.buffer).set(data, outPtr);
    record('resource_read', { handle, out_ptr: outPtr });
    return data.length;
  },
  resource_drop(handle) {
    const existed = state.resources.delete(handle);
    record('resource_drop', { handle });
    return existed ? 1 : 0;
  },
  ring_write(ptr, len) {
    state.ring = view(ptr, len).slice();
    record('ring_write', { ptr, len, value: readText(ptr, len) });
    return len;
  },
  ring_read(outPtr, max) {
    const count = Math.min(state.ring.length, max);
    new Uint8Array(memory.buffer).set(state.ring.subarray(0, count), outPtr);
    record('ring_read', { out_ptr: outPtr, max });
    return count;
  },
  provide(namePtr, nameLen, exportPtr, exportLen) {
    record('provide', {
      name: readText(namePtr, nameLen),
      name_len: nameLen,
      exportFn: readText(exportPtr, exportLen),
      export_len: exportLen,
    });
    return state.provideResult;
  },
  get(namePtr, nameLen) {
    record('get', { name: readText(namePtr, nameLen), len: nameLen });
    return state.getResult;
  },
  call(service, arg) {
    record('call', { service, arg });
    return state.callResult;
  },
  effect(exportPtr, exportLen) {
    record('effect', { exportFn: readText(exportPtr, exportLen), len: exportLen });
    return 0;
  },
  on(eventPtr, eventLen, handlerPtr, handlerLen) {
    record('on', {
      event: readText(eventPtr, eventLen),
      event_len: eventLen,
      handler: readText(handlerPtr, handlerLen),
      handler_len: handlerLen,
    });
    return 0;
  },
  emit(eventPtr, eventLen, arg) {
    record('emit', { event: readText(eventPtr, eventLen), len: eventLen, arg });
  },
};

const wac = createWac(hostImports, memory);

// 1. Every high-level API exists; the import module name is fixed.
const apiNames = [
  'log', 'provide', 'get', 'call', 'effect', 'on', 'emit',
  'resourceNew', 'resourceLen', 'resourceRead', 'resourceDrop',
  'ringWrite', 'ringRead',
];
for (const name of apiNames) {
  assert.equal(typeof wac[name], 'function', `missing API: ${name}`);
}
assert.equal(IMPORT_MODULE_NAME, 'wac');

// 2. log: UTF-8 byte encoding (a Chinese character is 3 bytes, not 1).
wac.log('中');
let call = last('log');
assert.equal(call.value, '中');
assert.equal(call.len, 3);
assert.deepEqual([...view(call.ptr, call.len)], [0xe4, 0xb8, 0xad]);

const logText = '中文日志 wac';
wac.log(logText);
call = last('log');
assert.equal(call.value, logText);
assert.equal(call.len, byteLength(logText));
assert.equal(readText(call.ptr, call.len), logText);

// 3. resource lifecycle: create, length, read into memory, drop.
const text = '你好, wac';
const expectedBytes = byteLength(text);
const handle = wac.resourceNew(text);
assert.equal(handle, 1);
call = last('resource_new');
assert.equal(call.value, text);
assert.equal(call.len, expectedBytes);
assert.equal(wac.resourceLen(handle), expectedBytes);

const outPtr = 8192;
assert.equal(wac.resourceRead(handle, outPtr), expectedBytes);
assert.equal(readText(outPtr, expectedBytes), text);
call = last('resource_read');
assert.equal(call.handle, handle);
assert.equal(call.out_ptr, outPtr);

assert.equal(wac.resourceDrop(handle), 1);
assert.equal(wac.resourceDrop(handle), 0);
assert.equal(wac.resourceLen(handle), 0);

// 4. provide / get: service handles, 0 means failure or absent service.
state.provideResult = 11;
const service = wac.provide('工具', '处理函数');
assert.equal(service, 11);
call = last('provide');
assert.equal(call.name, '工具');
assert.equal(call.name_len, byteLength('工具'));
assert.equal(call.exportFn, '处理函数');
assert.equal(call.export_len, byteLength('处理函数'));

state.provideResult = 0;
assert.equal(wac.provide('重复', 'fn'), 0);

state.getResult = 9;
assert.equal(wac.get('工具'), 9);
call = last('get');
assert.equal(call.name, '工具');
assert.equal(call.len, byteLength('工具'));

state.getResult = 0;
assert.equal(wac.get('不存在'), 0);

// 5. call: two integer handles cross the boundary.
const argHandle = wac.resourceNew('参数');
assert.equal(wac.call(service, argHandle), 55);
assert.deepEqual(last('call'), { kind: 'call', service, arg: argHandle });

// 6. effect / on / emit: string exports are UTF-8 encoded, handles stay numbers.
assert.equal(wac.effect('清理函数'), 0);
call = last('effect');
assert.equal(call.exportFn, '清理函数');
assert.equal(call.len, byteLength('清理函数'));

assert.equal(wac.on('回合', '处理器'), 0);
call = last('on');
assert.equal(call.event, '回合');
assert.equal(call.event_len, byteLength('回合'));
assert.equal(call.handler, '处理器');
assert.equal(call.handler_len, byteLength('处理器'));

assert.equal(wac.emit('回合', argHandle), undefined);
call = last('emit');
assert.equal(call.event, '回合');
assert.equal(call.len, byteLength('回合'));
assert.equal(call.arg, argHandle);

// 7. ring: bytes are written to memory on read and UTF-8 preserved.
const ringData = '环形缓冲中文';
const ringBytes = byteLength(ringData);
assert.equal(wac.ringWrite(ringData), ringBytes);
call = last('ring_write');
assert.equal(call.value, ringData);
assert.equal(call.len, ringBytes);

const ringOut = 16384;
assert.equal(wac.ringRead(ringOut, 128), ringBytes);
assert.equal(readText(ringOut, ringBytes), ringData);
assert.deepEqual(last('ring_read'), { kind: 'ring_read', out_ptr: ringOut, max: 128 });

// 8. The SDK uses only explicit imports; it must not touch globalThis.wac.
assert.equal(Object.hasOwn(globalThis, 'wac'), false);

console.log('PASS 13 APIs: UTF-8 (ptr, len) encoding, handles, resourceRead memory write');
