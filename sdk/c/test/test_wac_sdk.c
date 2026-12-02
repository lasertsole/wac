/*
 * Native mock host for the wac Flat ABI.
 *
 * These are the `wac` module imports that a real runtime injects. Defining
 * them locally lets the C SDK be compiled and exercised with plain gcc.
 */

#include "wac_sdk.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

#define RES_CAP 16
#define RES_BYTES 128

typedef struct {
    uint32_t handle;
    uint32_t len;
    char data[RES_BYTES];
    int used;
} Res;

static Res g_res[RES_CAP];
static uint32_t g_next_handle;

static char g_last_log[128];
static uint32_t g_last_log_len;
static int g_log_calls;

static char g_last_name[64];
static uint32_t g_last_name_len;
static char g_last_export[64];
static uint32_t g_last_export_len;
static int g_provide_calls;
static uint32_t g_provide_result;

static char g_last_get[64];
static uint32_t g_last_get_len;
static uint32_t g_get_result;
static int g_get_calls;

static uint32_t g_last_service;
static uint32_t g_last_arg;
static uint32_t g_call_result;
static int g_call_calls;

static char g_last_event[64];
static uint32_t g_last_event_len;
static char g_last_handler[64];
static uint32_t g_last_handler_len;
static int g_effect_calls;
static int g_on_calls;
static int g_emit_calls;
static uint32_t g_emit_arg;

static char g_ring[128];
static uint32_t g_ring_len;
static int g_drop_calls;

static void copy_in(char *dst, uint32_t cap, const char *src, uint32_t len)
{
    uint32_t i = 0;
    for (; i < len && i + 1 < cap; ++i) {
        dst[i] = src[i];
    }
    dst[i] = '\0';
}

static Res *find_res(uint32_t handle)
{
    uint32_t i;
    for (i = 0; i < RES_CAP; ++i) {
        if (g_res[i].used && g_res[i].handle == handle) {
            return &g_res[i];
        }
    }
    return NULL;
}

static void reset_mocks(void)
{
    memset(g_res, 0, sizeof(g_res));
    g_next_handle = 1;
    memset(g_last_log, 0, sizeof(g_last_log));
    g_last_log_len = 0;
    g_log_calls = 0;
    memset(g_last_name, 0, sizeof(g_last_name));
    g_last_name_len = 0;
    memset(g_last_export, 0, sizeof(g_last_export));
    g_last_export_len = 0;
    g_provide_calls = 0;
    g_provide_result = 1;
    memset(g_last_get, 0, sizeof(g_last_get));
    g_last_get_len = 0;
    g_get_result = 0;
    g_get_calls = 0;
    g_last_service = 0;
    g_last_arg = 0;
    g_call_result = 0;
    g_call_calls = 0;
    memset(g_last_event, 0, sizeof(g_last_event));
    g_last_event_len = 0;
    memset(g_last_handler, 0, sizeof(g_last_handler));
    g_last_handler_len = 0;
    g_effect_calls = 0;
    g_on_calls = 0;
    g_emit_calls = 0;
    g_emit_arg = 0;
    memset(g_ring, 0, sizeof(g_ring));
    g_ring_len = 0;
    g_drop_calls = 0;
}

/* ---------------------- wac import mock implementations ----------------- */

void wac_log(const char *ptr, uint32_t len)
{
    ++g_log_calls;
    g_last_log_len = len;
    copy_in(g_last_log, (uint32_t)sizeof(g_last_log), ptr, len);
}

uint32_t wac_resource_new(const char *ptr, uint32_t len)
{
    uint32_t i;
    Res *r;
    for (i = 0; i < RES_CAP; ++i) {
        if (!g_res[i].used) {
            break;
        }
    }
    if (i == RES_CAP) {
        return 0;
    }
    r = &g_res[i];
    r->used = 1;
    r->handle = g_next_handle++;
    r->len = len;
    copy_in(r->data, (uint32_t)sizeof(r->data), ptr, len);
    return r->handle;
}

uint32_t wac_resource_len(uint32_t handle)
{
    Res *r = find_res(handle);
    return r == NULL ? 0 : r->len;
}

uint32_t wac_resource_read(uint32_t handle, char *out_ptr)
{
    uint32_t i;
    Res *r = find_res(handle);
    if (r == NULL) {
        return 0;
    }
    for (i = 0; i < r->len; ++i) {
        out_ptr[i] = r->data[i];
    }
    return r->len;
}

uint32_t wac_resource_drop(uint32_t handle)
{
    Res *r = find_res(handle);
    if (r == NULL) {
        return 0;
    }
    r->used = 0;
    ++g_drop_calls;
    return 1;
}

uint32_t wac_ring_write(const char *ptr, uint32_t len)
{
    uint32_t i;
    g_ring_len = len;
    for (i = 0; i < len && i < (uint32_t)sizeof(g_ring); ++i) {
        g_ring[i] = ptr[i];
    }
    return len;
}

uint32_t wac_ring_read(char *out_ptr, uint32_t max)
{
    uint32_t i;
    uint32_t n = g_ring_len < max ? g_ring_len : max;
    for (i = 0; i < n; ++i) {
        out_ptr[i] = g_ring[i];
    }
    return n;
}

uint32_t wac_provide(const char *name_ptr, uint32_t name_len,
                     const char *export_ptr, uint32_t export_len)
{
    ++g_provide_calls;
    g_last_name_len = name_len;
    copy_in(g_last_name, (uint32_t)sizeof(g_last_name), name_ptr, name_len);
    g_last_export_len = export_len;
    copy_in(g_last_export, (uint32_t)sizeof(g_last_export), export_ptr, export_len);
    return g_provide_result;
}

uint32_t wac_get(const char *name_ptr, uint32_t name_len)
{
    ++g_get_calls;
    g_last_get_len = name_len;
    copy_in(g_last_get, (uint32_t)sizeof(g_last_get), name_ptr, name_len);
    return g_get_result;
}

uint32_t wac_call(uint32_t service, uint32_t arg)
{
    ++g_call_calls;
    g_last_service = service;
    g_last_arg = arg;
    return g_call_result;
}

uint32_t wac_effect(const char *export_ptr, uint32_t export_len)
{
    ++g_effect_calls;
    g_last_export_len = export_len;
    copy_in(g_last_export, (uint32_t)sizeof(g_last_export), export_ptr, export_len);
    return 0;
}

uint32_t wac_on(const char *event_ptr, uint32_t event_len,
                const char *handler_ptr, uint32_t handler_len)
{
    ++g_on_calls;
    g_last_event_len = event_len;
    copy_in(g_last_event, (uint32_t)sizeof(g_last_event), event_ptr, event_len);
    g_last_handler_len = handler_len;
    copy_in(g_last_handler, (uint32_t)sizeof(g_last_handler), handler_ptr, handler_len);
    return 0;
}

void wac_emit(const char *event_ptr, uint32_t event_len, uint32_t arg)
{
    ++g_emit_calls;
    g_last_event_len = event_len;
    copy_in(g_last_event, (uint32_t)sizeof(g_last_event), event_ptr, event_len);
    g_emit_arg = arg;
}

/* ------------------------------- test cases ----------------------------- */

static void test_log(void)
{
    const char *msg = "hello from c";
    uint32_t n = (uint32_t)strlen(msg);
    reset_mocks();
    wac_sdk_log(msg, n);
    assert(g_log_calls == 1);
    assert(g_last_log_len == n);
    assert(strcmp(g_last_log, msg) == 0);
}

static void test_provide(void)
{
    uint32_t h;
    reset_mocks();
    h = wac_sdk_provide("echo", 4, "echo_fn", 7);
    assert(h == 1);
    assert(g_provide_calls == 1);
    assert(g_last_name_len == 4);
    assert(strcmp(g_last_name, "echo") == 0);
    assert(g_last_export_len == 7);
    assert(strcmp(g_last_export, "echo_fn") == 0);

    g_provide_result = 0;
    assert(wac_sdk_provide("echo", 4, "echo_fn", 7) == 0);
    assert(g_provide_calls == 2);
}

static void test_get(void)
{
    uint32_t h;
    reset_mocks();
    g_get_result = 9;
    h = wac_sdk_get("echo", 4);
    assert(h == 9);
    assert(g_get_calls == 1);
    assert(g_last_get_len == 4);
    assert(strcmp(g_last_get, "echo") == 0);

    g_get_result = 0;
    assert(wac_sdk_get("missing", 7) == 0);
    assert(g_get_calls == 2);
}

static void test_call(void)
{
    uint32_t r;
    reset_mocks();
    g_call_result = 55;
    r = wac_sdk_call(9, 3);
    assert(r == 55);
    assert(g_call_calls == 1);
    assert(g_last_service == 9);
    assert(g_last_arg == 3);
}

static void test_effect(void)
{
    uint32_t rc;
    reset_mocks();
    rc = wac_sdk_effect("cleanup", 7);
    assert(rc == 0);
    assert(g_effect_calls == 1);
    assert(g_last_export_len == 7);
    assert(strcmp(g_last_export, "cleanup") == 0);
}

static void test_on(void)
{
    uint32_t rc;
    reset_mocks();
    rc = wac_sdk_on("turn", 4, "on_turn", 7);
    assert(rc == 0);
    assert(g_on_calls == 1);
    assert(g_last_event_len == 4);
    assert(strcmp(g_last_event, "turn") == 0);
    assert(g_last_handler_len == 7);
    assert(strcmp(g_last_handler, "on_turn") == 0);
}

static void test_emit(void)
{
    reset_mocks();
    wac_sdk_emit("turn", 4, 77);
    assert(g_emit_calls == 1);
    assert(g_last_event_len == 4);
    assert(strcmp(g_last_event, "turn") == 0);
    assert(g_emit_arg == 77);
}

static void test_resource(void)
{
    const char *payload = "abc";
    uint32_t h;
    char buf[16];
    reset_mocks();
    h = wac_sdk_resource_new(payload, 3);
    assert(h != 0);
    assert(wac_sdk_resource_len(h) == 3);
    memset(buf, 0, sizeof(buf));
    assert(wac_sdk_resource_read(h, buf) == 3);
    assert(memcmp(buf, payload, 3) == 0);
    assert(wac_sdk_resource_drop(h) == 1);
    assert(g_drop_calls == 1);
    assert(wac_sdk_resource_len(h) == 0);
}

static void test_ring(void)
{
    char out[8];
    reset_mocks();
    assert(wac_sdk_ring_write("hi", 2) == 2);
    memset(out, 0, sizeof(out));
    assert(wac_sdk_ring_read(out, 8) == 2);
    assert(memcmp(out, "hi", 2) == 0);
}

int main(void)
{
    test_log();
    printf("PASS log\n");
    test_provide();
    printf("PASS provide\n");
    test_get();
    printf("PASS get\n");
    test_call();
    printf("PASS call\n");
    test_effect();
    printf("PASS effect\n");
    test_on();
    printf("PASS on\n");
    test_emit();
    printf("PASS emit\n");
    test_resource();
    printf("PASS resource_*\n");
    test_ring();
    printf("PASS ring_*\n");
    printf("ALL C SDK TESTS PASSED\n");
    return 0;
}
