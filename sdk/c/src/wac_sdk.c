#include "wac_sdk.h"

/* Thin forwarding layer: the high-level API is intentionally a 1:1 mapping
 * onto the Flat ABI imports declared in wac_sdk.h. No third-party deps. */

void wac_sdk_log(const char *msg, uint32_t len)
{
    wac_log(msg, len);
}

uint32_t wac_sdk_provide(const char *name, uint32_t name_len,
                         const char *export_fn, uint32_t export_len)
{
    return wac_provide(name, name_len, export_fn, export_len);
}

uint32_t wac_sdk_get(const char *name, uint32_t name_len)
{
    return wac_get(name, name_len);
}

uint32_t wac_sdk_call(uint32_t service, uint32_t arg)
{
    return wac_call(service, arg);
}

uint32_t wac_sdk_effect(const char *export_fn, uint32_t export_len)
{
    return wac_effect(export_fn, export_len);
}

uint32_t wac_sdk_on(const char *event, uint32_t event_len,
                    const char *handler, uint32_t handler_len)
{
    return wac_on(event, event_len, handler, handler_len);
}

void wac_sdk_emit(const char *event, uint32_t event_len, uint32_t arg)
{
    wac_emit(event, event_len, arg);
}

uint32_t wac_sdk_resource_new(const char *ptr, uint32_t len)
{
    return wac_resource_new(ptr, len);
}

uint32_t wac_sdk_resource_len(uint32_t handle)
{
    return wac_resource_len(handle);
}

uint32_t wac_sdk_resource_read(uint32_t handle, char *out_ptr)
{
    return wac_resource_read(handle, out_ptr);
}

uint32_t wac_sdk_resource_drop(uint32_t handle)
{
    return wac_resource_drop(handle);
}

uint32_t wac_sdk_ring_write(const char *ptr, uint32_t len)
{
    return wac_ring_write(ptr, len);
}

uint32_t wac_sdk_ring_read(char *out_ptr, uint32_t max)
{
    return wac_ring_read(out_ptr, max);
}
