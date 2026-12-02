/* Native mock of the 13 Flat ABI imports in sdk/ABI.md.
 *
 * Built by test/run.sh as libwac.so. The 13 wac_* exports reproduce the
 * runtime contract; the extra mock_* exports let the C# console test inspect
 * the (ptr, len) bytes and handles that arrived at each import.
 */
#include <stdint.h>
#include <string.h>

/* gcc predeclares math.h's log(double); our Flat ABI import is named "log"
 * with an unrelated signature. Suppress only that builtin mismatch. */
#if defined(__GNUC__)
#pragma GCC diagnostic ignored "-Wbuiltin-declaration-mismatch"
#endif

#define MAX_BYTES 256
#define MAX_CALLS 128
#define MAX_RES 64

typedef struct {
    const char *fn;
    unsigned char a[MAX_BYTES];
    int a_len;
    unsigned char b[MAX_BYTES];
    int b_len;
    uint32_t h1;
    uint32_t h2;
} Call;

typedef struct {
    uint32_t used;
    uint32_t handle;
    int len;
    unsigned char bytes[MAX_BYTES];
} Resource;

static Call g_calls[MAX_CALLS];
static int g_count;
static Resource g_res[MAX_RES];
static uint32_t g_next_handle = 1;
static uint32_t g_get_handle;
static uint32_t g_call_result;
static unsigned char g_ring[MAX_BYTES];
static int g_ring_len;

static Call *next_call(const char *fn)
{
    Call *c;
    if (g_count >= MAX_CALLS) return NULL;
    c = &g_calls[g_count++];
    memset(c, 0, sizeof(*c));
    c->fn = fn;
    return c;
}

static int clamp_len(int len)
{
    if (len < 0) return 0;
    return len > MAX_BYTES ? MAX_BYTES : len;
}

static void save_bytes(unsigned char *dst, int *dst_len, const unsigned char *src, int len)
{
    len = clamp_len(len);
    if (len > 0 && src != NULL) memcpy(dst, src, (size_t)len);
    *dst_len = len;
}

static int res_insert(const unsigned char *bytes, int len)
{
    int i;
    for (i = 0; i < MAX_RES; ++i) {
        if (!g_res[i].used) {
            uint32_t h = g_next_handle++;
            g_res[i].used = 1;
            g_res[i].handle = h;
            save_bytes(g_res[i].bytes, &g_res[i].len, bytes, len);
            return (int)h;
        }
    }
    return 0;
}

static Resource *res_find(uint32_t handle)
{
    int i;
    for (i = 0; i < MAX_RES; ++i) {
        if (g_res[i].used && g_res[i].handle == handle) return &g_res[i];
    }
    return NULL;
}

/* --- the 13 Flat ABI imports ------------------------------------------ */

void log(const unsigned char *ptr, int len)
{
    Call *c = next_call("log");
    if (c) save_bytes(c->a, &c->a_len, ptr, len);
}

uint32_t resource_new(const unsigned char *ptr, int len)
{
    Call *c = next_call("resource_new");
    if (c) save_bytes(c->a, &c->a_len, ptr, len);
    return (uint32_t)res_insert(ptr, len);
}

int32_t resource_len(uint32_t handle)
{
    Call *c = next_call("resource_len");
    Resource *r = res_find(handle);
    if (c) c->h1 = handle;
    return r ? (int32_t)r->len : 0;
}

int32_t resource_read(uint32_t handle, unsigned char *out_ptr)
{
    Call *c = next_call("resource_read");
    Resource *r = res_find(handle);
    if (c) c->h1 = handle;
    if (!r) return 0;
    if (out_ptr != NULL && r->len > 0) memcpy(out_ptr, r->bytes, (size_t)r->len);
    return r->len;
}

int32_t resource_drop(uint32_t handle)
{
    Call *c = next_call("resource_drop");
    Resource *r = res_find(handle);
    if (c) c->h1 = handle;
    if (!r) return 0;
    r->used = 0;
    return 1;
}

int32_t ring_write(const unsigned char *ptr, int len)
{
    Call *c = next_call("ring_write");
    if (c) save_bytes(c->a, &c->a_len, ptr, len);
    save_bytes(g_ring, &g_ring_len, ptr, len);
    return g_ring_len;
}

int32_t ring_read(unsigned char *out_ptr, int max)
{
    Call *c = next_call("ring_read");
    int n = g_ring_len;
    if (n > max) n = max;
    if (n < 0) n = 0;
    if (c) c->h1 = (uint32_t)max;
    if (out_ptr != NULL && n > 0) memcpy(out_ptr, g_ring, (size_t)n);
    return n;
}

uint32_t provide(const unsigned char *name_ptr, int name_len,
                 const unsigned char *export_ptr, int export_len)
{
    Call *c = next_call("provide");
    if (c) {
        save_bytes(c->a, &c->a_len, name_ptr, name_len);
        save_bytes(c->b, &c->b_len, export_ptr, export_len);
    }
    return g_next_handle++;
}

uint32_t get(const unsigned char *name_ptr, int name_len)
{
    Call *c = next_call("get");
    if (c) save_bytes(c->a, &c->a_len, name_ptr, name_len);
    return g_get_handle;
}

uint32_t call(uint32_t service, uint32_t arg)
{
    Call *c = next_call("call");
    if (c) {
        c->h1 = service;
        c->h2 = arg;
    }
    return g_call_result;
}

uint32_t effect(const unsigned char *export_ptr, int export_len)
{
    Call *c = next_call("effect");
    if (c) save_bytes(c->a, &c->a_len, export_ptr, export_len);
    return 0; /* the real host returns 0 on success */
}

uint32_t on(const unsigned char *event_ptr, int event_len,
            const unsigned char *handler_ptr, int handler_len)
{
    Call *c = next_call("on");
    if (c) {
        save_bytes(c->a, &c->a_len, event_ptr, event_len);
        save_bytes(c->b, &c->b_len, handler_ptr, handler_len);
    }
    return 0;
}

void emit(const unsigned char *event_ptr, int event_len, uint32_t arg)
{
    Call *c = next_call("emit");
    if (c) {
        save_bytes(c->a, &c->a_len, event_ptr, event_len);
        c->h1 = arg;
    }
}

/* --- introspection used by the C# test -------------------------------- */

void mock_reset(void)
{
    memset(g_calls, 0, sizeof(g_calls));
    memset(g_res, 0, sizeof(g_res));
    memset(g_ring, 0, sizeof(g_ring));
    g_count = 0;
    g_next_handle = 1;
    g_get_handle = 0;
    g_call_result = 0;
    g_ring_len = 0;
}

int mock_count(void)
{
    return g_count;
}

const char *mock_fn(int i)
{
    if (i < 0 || i >= g_count) return "";
    return g_calls[i].fn;
}

int mock_a_len(int i)
{
    if (i < 0 || i >= g_count) return 0;
    return g_calls[i].a_len;
}

void mock_a(int i, unsigned char *out)
{
    if (i < 0 || i >= g_count || out == NULL) return;
    if (g_calls[i].a_len > 0)
        memcpy(out, g_calls[i].a, (size_t)g_calls[i].a_len);
}

int mock_b_len(int i)
{
    if (i < 0 || i >= g_count) return 0;
    return g_calls[i].b_len;
}

void mock_b(int i, unsigned char *out)
{
    if (i < 0 || i >= g_count || out == NULL) return;
    if (g_calls[i].b_len > 0)
        memcpy(out, g_calls[i].b, (size_t)g_calls[i].b_len);
}

uint32_t mock_h1(int i)
{
    if (i < 0 || i >= g_count) return 0;
    return g_calls[i].h1;
}

uint32_t mock_h2(int i)
{
    if (i < 0 || i >= g_count) return 0;
    return g_calls[i].h2;
}

void mock_set_get(uint32_t handle)
{
    g_get_handle = handle;
}

void mock_set_call(uint32_t result)
{
    g_call_result = result;
}
