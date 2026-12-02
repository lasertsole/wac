/*
 * Native mock host for the wac Flat ABI, used by the C++ SDK tests.
 * The C SDK object is linked in; these `wac` imports satisfy its references.
 */

#include "wac_sdk.hpp"

#include <cassert>
#include <cstdio>
#include <cstring>
#include <map>
#include <string>
#include <utility>

namespace {

std::map<uint32_t, std::string> g_resources;
uint32_t g_next_handle = 1;

std::string g_last_log;
std::string g_last_name;
std::string g_last_export;
std::string g_last_get;
std::string g_last_event;
std::string g_last_handler;
std::string g_ring;

uint32_t g_provide_result = 1;
uint32_t g_get_result = 0;
uint32_t g_call_result = 0;
uint32_t g_last_service = 0;
uint32_t g_last_arg = 0;
uint32_t g_emit_arg = 0;

int g_log_calls = 0;
int g_provide_calls = 0;
int g_get_calls = 0;
int g_call_calls = 0;
int g_effect_calls = 0;
int g_on_calls = 0;
int g_emit_calls = 0;
int g_drop_calls = 0;

std::string make_string(const char *ptr, uint32_t len)
{
    return len == 0 ? std::string() : std::string(ptr, static_cast<std::size_t>(len));
}

void reset_mocks()
{
    g_resources.clear();
    g_next_handle = 1;
    g_last_log.clear();
    g_last_name.clear();
    g_last_export.clear();
    g_last_get.clear();
    g_last_event.clear();
    g_last_handler.clear();
    g_ring.clear();
    g_provide_result = 1;
    g_get_result = 0;
    g_call_result = 0;
    g_last_service = 0;
    g_last_arg = 0;
    g_emit_arg = 0;
    g_log_calls = 0;
    g_provide_calls = 0;
    g_get_calls = 0;
    g_call_calls = 0;
    g_effect_calls = 0;
    g_on_calls = 0;
    g_emit_calls = 0;
    g_drop_calls = 0;
}

} /* namespace */

/* --------------- extern "C" mock implementations of `wac` --------------- */

extern "C" void wac_log(const char *ptr, uint32_t len)
{
    ++g_log_calls;
    g_last_log = make_string(ptr, len);
}

extern "C" uint32_t wac_resource_new(const char *ptr, uint32_t len)
{
    uint32_t h = g_next_handle++;
    g_resources[h] = make_string(ptr, len);
    return h;
}

extern "C" uint32_t wac_resource_len(uint32_t handle)
{
    std::map<uint32_t, std::string>::const_iterator it = g_resources.find(handle);
    return it == g_resources.end() ? 0 : static_cast<uint32_t>(it->second.size());
}

extern "C" uint32_t wac_resource_read(uint32_t handle, char *out_ptr)
{
    std::map<uint32_t, std::string>::const_iterator it = g_resources.find(handle);
    if (it == g_resources.end()) {
        return 0;
    }
    for (std::size_t i = 0; i < it->second.size(); ++i) {
        out_ptr[i] = it->second[i];
    }
    return static_cast<uint32_t>(it->second.size());
}

extern "C" uint32_t wac_resource_drop(uint32_t handle)
{
    if (g_resources.erase(handle) == 0) {
        return 0;
    }
    ++g_drop_calls;
    return 1;
}

extern "C" uint32_t wac_ring_write(const char *ptr, uint32_t len)
{
    g_ring = make_string(ptr, len);
    return len;
}

extern "C" uint32_t wac_ring_read(char *out_ptr, uint32_t max)
{
    std::size_t n = g_ring.size() < max ? g_ring.size() : static_cast<std::size_t>(max);
    for (std::size_t i = 0; i < n; ++i) {
        out_ptr[i] = g_ring[i];
    }
    return static_cast<uint32_t>(n);
}

extern "C" uint32_t wac_provide(const char *name_ptr, uint32_t name_len,
                                const char *export_ptr, uint32_t export_len)
{
    ++g_provide_calls;
    g_last_name = make_string(name_ptr, name_len);
    g_last_export = make_string(export_ptr, export_len);
    return g_provide_result;
}

extern "C" uint32_t wac_get(const char *name_ptr, uint32_t name_len)
{
    ++g_get_calls;
    g_last_get = make_string(name_ptr, name_len);
    return g_get_result;
}

extern "C" uint32_t wac_call(uint32_t service, uint32_t arg)
{
    ++g_call_calls;
    g_last_service = service;
    g_last_arg = arg;
    return g_call_result;
}

extern "C" uint32_t wac_effect(const char *export_ptr, uint32_t export_len)
{
    ++g_effect_calls;
    g_last_export = make_string(export_ptr, export_len);
    return 0;
}

extern "C" uint32_t wac_on(const char *event_ptr, uint32_t event_len,
                           const char *handler_ptr, uint32_t handler_len)
{
    ++g_on_calls;
    g_last_event = make_string(event_ptr, event_len);
    g_last_handler = make_string(handler_ptr, handler_len);
    return 0;
}

extern "C" void wac_emit(const char *event_ptr, uint32_t event_len, uint32_t arg)
{
    ++g_emit_calls;
    g_last_event = make_string(event_ptr, event_len);
    g_emit_arg = arg;
}

/* ------------------------------ test cases ------------------------------ */

static void test_log()
{
    reset_mocks();
    wac::Wac::log("cpp log");
    assert(g_log_calls == 1);
    assert(g_last_log == "cpp log");
}

static void test_provide()
{
    reset_mocks();
    wac::ServiceHandle svc = wac::Wac::provide("echo", "echo_fn");
    assert(svc.handle() == 1);
    assert(static_cast<bool>(svc));
    assert(g_provide_calls == 1);
    assert(g_last_name == "echo");
    assert(g_last_export == "echo_fn");

    g_provide_result = 0;
    wac::ServiceHandle bad = wac::Wac::provide("echo", "echo_fn");
    assert(bad.handle() == 0);
    assert(!static_cast<bool>(bad));
}

static void test_get()
{
    reset_mocks();
    g_get_result = 9;
    wac::ServiceHandle svc = wac::Wac::get("echo");
    assert(svc.handle() == 9);
    assert(g_get_calls == 1);
    assert(g_last_get == "echo");

    g_get_result = 0;
    assert(!static_cast<bool>(wac::Wac::get("missing")));
}

static void test_call_and_resource()
{
    reset_mocks();
    g_call_result = 55;
    g_resources[55] = "result";
    int drops_before = g_drop_calls;
    {
        wac::Resource arg("hello");
        assert(arg.handle() == 1);
        assert(static_cast<bool>(arg));
        assert(arg.len() == 5);
        assert(arg.read() == "hello");

        wac::Resource result = wac::Wac::call(wac::ServiceHandle(9), arg);
        assert(result.handle() == 55);
        assert(result.read() == "result");
        assert(g_call_calls == 1);
        assert(g_last_service == 9);
        assert(g_last_arg == arg.handle());
        assert(g_drop_calls == drops_before);
    }
    assert(g_drop_calls == drops_before + 2);
}

static void test_move_and_release()
{
    reset_mocks();
    uint32_t leaked = 0;
    {
        wac::Resource a("xy");
        wac::Resource b(std::move(a));
        assert(b.handle() == 1);
        assert(a.handle() == 0);
        assert(b.read() == "xy");
        leaked = b.release();
        assert(leaked == 1);
        assert(b.handle() == 0);
    }
    assert(g_drop_calls == 0);
    assert(wac_sdk_resource_drop(leaked) == 1);
    assert(g_drop_calls == 1);
}

static void test_effect_on_emit()
{
    reset_mocks();
    assert(wac::Wac::effect("cleanup") == 0);
    assert(g_effect_calls == 1);
    assert(g_last_export == "cleanup");

    assert(wac::Wac::on("turn", "on_turn") == 0);
    assert(g_on_calls == 1);
    assert(g_last_event == "turn");
    assert(g_last_handler == "on_turn");

    {
        wac::Resource arg("data");
        wac::Wac::emit("turn", arg);
        assert(g_emit_calls == 1);
        assert(g_last_event == "turn");
        assert(g_emit_arg == arg.handle());
    }
}

static void test_ring()
{
    reset_mocks();
    assert(wac::Wac::ring_write("hi") == 2);
    char out[8] = {0};
    assert(wac::Wac::ring_read(out, 8) == 2);
    assert(std::memcmp(out, "hi", 2) == 0);
}

int main()
{
    test_log();
    std::printf("PASS log\n");
    test_provide();
    std::printf("PASS provide\n");
    test_get();
    std::printf("PASS get\n");
    test_call_and_resource();
    std::printf("PASS call/resource\n");
    test_move_and_release();
    std::printf("PASS move/release\n");
    test_effect_on_emit();
    std::printf("PASS effect/on/emit\n");
    test_ring();
    std::printf("PASS ring_*\n");
    std::printf("ALL C++ SDK TESTS PASSED\n");
    return 0;
}
