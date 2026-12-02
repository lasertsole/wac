/*
 * Example Flat ABI plugin (C).
 *
 * Exports:
 *   apply   () -> i32                 host calls this on activation
 *   dispose () -> i32                 host calls this on unload
 *   echo_fn (arg_handle: u32) -> u32  registered as the "echo" service
 *
 * Build for wasm with the command in sdk/c/README.md. Native builds with gcc
 * are also fine (the imports resolve against a mock host in the tests).
 */

#include "wac_sdk.h"

/* Provider function: wrap the caller's payload with an "echo:" prefix. */
WAC_EXPORT uint32_t echo_fn(uint32_t arg)
{
    char payload[128];
    char result[140];
    uint32_t len = wac_sdk_resource_len(arg);
    uint32_t i = 0;
    const char *prefix = "echo:";
    uint32_t prefix_len = 5;

    if (len > sizeof(payload)) {
        len = sizeof(payload);
    }
    if (len != 0) {
        wac_sdk_resource_read(arg, payload);
    }
    for (i = 0; i < prefix_len; ++i) {
        result[i] = prefix[i];
    }
    for (i = 0; i < len; ++i) {
        result[prefix_len + i] = payload[i];
    }
    return wac_sdk_resource_new(result, prefix_len + len);
}

/* Cordis apply(ctx) equivalent. */
WAC_EXPORT int apply(void)
{
    uint32_t service = wac_sdk_provide("echo", 4, "echo_fn", 7);
    if (service == 0) {
        wac_sdk_log("failed to provide echo service", 30);
        return 1;
    }
    wac_sdk_log("echo service ready", 18);
    return 0;
}

/* Optional cleanup export. */
WAC_EXPORT int dispose(void)
{
    wac_sdk_log("dispose", 7);
    return 0;
}
