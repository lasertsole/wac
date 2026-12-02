#ifndef WAC_SDK_HPP
#define WAC_SDK_HPP

#include <cstdint>
#include <string>
#include <string_view>

/* Relative path keeps the C++ SDK self-contained: it wraps the C SDK, which
 * is the implementation of the Flat ABI described in sdk/ABI.md. */
#include "../../c/include/wac_sdk.h"

namespace wac {

namespace detail {
inline const char *data_or_empty(std::string_view s) noexcept
{
    return s.empty() ? "" : s.data();
}
inline uint32_t len_of(std::string_view s) noexcept
{
    return static_cast<uint32_t>(s.size());
}
} /* namespace detail */

/* Owns a host resource handle. Handle 0 is the "empty" state. */
class Resource {
public:
    Resource() noexcept;
    explicit Resource(const char *ptr, uint32_t len) noexcept;
    explicit Resource(std::string_view text) noexcept;
    ~Resource();

    Resource(const Resource &) = delete;
    Resource &operator=(const Resource &) = delete;
    Resource(Resource &&other) noexcept;
    Resource &operator=(Resource &&other) noexcept;

    /* Take ownership of a handle returned by a host import (e.g. wac.call). */
    static Resource adopt(uint32_t handle) noexcept;

    uint32_t handle() const noexcept;
    explicit operator bool() const noexcept;
    uint32_t len() const noexcept;
    std::string read() const;

    /* Give up ownership without dropping the handle. */
    uint32_t release() noexcept;
    void reset() noexcept;

private:
    uint32_t handle_;
};

/* Non-owning service handle. The host keeps the disposer for provide(). */
class ServiceHandle {
public:
    ServiceHandle() noexcept;
    explicit ServiceHandle(uint32_t handle) noexcept;

    uint32_t handle() const noexcept;
    explicit operator bool() const noexcept;

private:
    uint32_t handle_;
};

/* High-level Cordis-like API over the Flat ABI imports. */
struct Wac {
    static void log(std::string_view msg);

    static ServiceHandle provide(std::string_view name, std::string_view export_fn);
    static ServiceHandle get(std::string_view name);
    static Resource call(const ServiceHandle &service, const Resource &arg);

    static uint32_t effect(std::string_view export_fn);
    static uint32_t on(std::string_view event, std::string_view handler);
    static void emit(std::string_view event, const Resource &arg);

    static Resource resource(std::string_view text);
    static uint32_t ring_write(std::string_view data);
    static uint32_t ring_read(char *out_ptr, uint32_t max);
};

} /* namespace wac */

#endif /* WAC_SDK_HPP */
