/*
 * Example Flat ABI plugin (C++).
 *
 * Exports apply / dispose / echo_fn, mirroring sdk/c/examples/provider.c.
 * The C++ wrapper is built on top of the same C SDK Flat ABI imports.
 */

#include "wac_sdk.hpp"

extern "C" WAC_EXPORT uint32_t echo_fn(uint32_t arg)
{
    wac::Resource input = wac::Resource::adopt(arg);
    std::string payload = input.read();
    wac::Resource output(std::string("echo:") + payload);
    return output.release();
}

extern "C" WAC_EXPORT int apply()
{
    wac::ServiceHandle service = wac::Wac::provide("echo", "echo_fn");
    if (!service) {
        wac::Wac::log("failed to provide echo service");
        return 1;
    }
    wac::Wac::log("echo service ready");
    return 0;
}

extern "C" WAC_EXPORT int dispose()
{
    wac::Wac::log("dispose");
    return 0;
}
