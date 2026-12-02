#ifndef WAC_SDK_H
#define WAC_SDK_H

#include <stdint.h>

/*
 * wac Flat ABI C SDK.
 *
 * The runtime truth source is sdk/ABI.md: every host import lives in the
 * `wac` module and only (ptr, len) UTF-8 pairs or u32 handles cross the
 * boundary. Handle value 0 always means failure / not found.
 *
 * sdk/<lang>/src/generated/ contains Component Model preview bindings; those are
 * NOT loadable by the current core-wasm host. This SDK is the Flat ABI path.
 */

/* On wasm targets the import module must be `wac` (see sdk/ABI.md). */
#if defined(__wasm__) || defined(__wasm32__) || defined(__wasm64__) || defined(EMSCRIPTEN)
#define WAC_IMPORT __attribute__((import_module("wac")))
#define WAC_IMPORT_NAME(name) __attribute__((import_name(name)))
#define WAC_EXPORT __attribute__((used, visibility("default")))
#else
#define WAC_IMPORT
#define WAC_IMPORT_NAME(name)
#define WAC_EXPORT
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* ------------------------------------------------------------------------- *
 * Raw Flat ABI imports.
 *
 * The C symbols are prefixed to avoid collisions with libc (e.g. `log`),
 * while import_name() restores the exact host import names for wasm builds.
 * ------------------------------------------------------------------------- */
extern void wac_log(const char *ptr, uint32_t len) WAC_IMPORT WAC_IMPORT_NAME("log");

extern uint32_t wac_resource_new(const char *ptr, uint32_t len)
    WAC_IMPORT WAC_IMPORT_NAME("resource_new");
extern uint32_t wac_resource_len(uint32_t handle) WAC_IMPORT WAC_IMPORT_NAME("resource_len");
extern uint32_t wac_resource_read(uint32_t handle, char *out_ptr)
    WAC_IMPORT WAC_IMPORT_NAME("resource_read");
extern uint32_t wac_resource_drop(uint32_t handle) WAC_IMPORT WAC_IMPORT_NAME("resource_drop");

extern uint32_t wac_ring_write(const char *ptr, uint32_t len)
    WAC_IMPORT WAC_IMPORT_NAME("ring_write");
extern uint32_t wac_ring_read(char *out_ptr, uint32_t max)
    WAC_IMPORT WAC_IMPORT_NAME("ring_read");

extern uint32_t wac_provide(const char *name_ptr, uint32_t name_len,
                            const char *export_ptr, uint32_t export_len)
    WAC_IMPORT WAC_IMPORT_NAME("provide");
extern uint32_t wac_get(const char *name_ptr, uint32_t name_len)
    WAC_IMPORT WAC_IMPORT_NAME("get");
extern uint32_t wac_call(uint32_t service, uint32_t arg)
    WAC_IMPORT WAC_IMPORT_NAME("call");
extern uint32_t wac_effect(const char *export_ptr, uint32_t export_len)
    WAC_IMPORT WAC_IMPORT_NAME("effect");
extern uint32_t wac_on(const char *event_ptr, uint32_t event_len,
                       const char *handler_ptr, uint32_t handler_len)
    WAC_IMPORT WAC_IMPORT_NAME("on");
extern void wac_emit(const char *event_ptr, uint32_t event_len, uint32_t arg)
    WAC_IMPORT WAC_IMPORT_NAME("emit");

/* ------------------------------------------------------------------------- *
 * High-level SDK API. Strings are always UTF-8 (const char*, uint32_t len).
 * ------------------------------------------------------------------------- */

/* ctx.logger.info(message) */
void wac_sdk_log(const char *msg, uint32_t len);

/* ctx.provide(name, export_fn) -> service handle (0 on duplicate/failure) */
uint32_t wac_sdk_provide(const char *name, uint32_t name_len,
                         const char *export_fn, uint32_t export_len);

/* ctx.<name> lookup -> service handle (0 when not ready) */
uint32_t wac_sdk_get(const char *name, uint32_t name_len);

/* call a provider service with an argument handle -> result handle */
uint32_t wac_sdk_call(uint32_t service, uint32_t arg);

/* ctx.effect(cleanup_export_fn) */
uint32_t wac_sdk_effect(const char *export_fn, uint32_t export_len);

/* ctx.on(event, handler_export_fn) */
uint32_t wac_sdk_on(const char *event, uint32_t event_len,
                    const char *handler, uint32_t handler_len);

/* ctx.emit(event, arg_handle) */
void wac_sdk_emit(const char *event, uint32_t event_len, uint32_t arg);

/* Wrap UTF-8 bytes into a host resource handle. */
uint32_t wac_sdk_resource_new(const char *ptr, uint32_t len);

/* Payload byte length of a resource handle (0 for an invalid handle). */
uint32_t wac_sdk_resource_len(uint32_t handle);

/*
 * Copy the payload into out_ptr and return the number of bytes written.
 * The caller must provide at least wac_sdk_resource_len(handle) bytes.
 */
uint32_t wac_sdk_resource_read(uint32_t handle, char *out_ptr);

/* Release a resource handle; returns non-zero on success. */
uint32_t wac_sdk_resource_drop(uint32_t handle);

/* Shared ring buffer helpers. */
uint32_t wac_sdk_ring_write(const char *ptr, uint32_t len);
uint32_t wac_sdk_ring_read(char *out_ptr, uint32_t max);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* WAC_SDK_H */
