#include "wac_sdk.hpp"

/* C++ layer: string_view convenience + RAII on top of the C SDK. The C SDK
 * object is compiled by gcc and linked here (see test/run.sh). */

namespace wac {

Resource::Resource() noexcept : handle_(0) {}

Resource::Resource(const char *ptr, uint32_t len) noexcept
    : handle_(wac_sdk_resource_new(ptr, len))
{
}

Resource::Resource(std::string_view text) noexcept
    : Resource(detail::data_or_empty(text), detail::len_of(text))
{
}

Resource::~Resource()
{
    reset();
}

Resource::Resource(Resource &&other) noexcept : handle_(other.handle_)
{
    other.handle_ = 0;
}

Resource &Resource::operator=(Resource &&other) noexcept
{
    if (this != &other) {
        reset();
        handle_ = other.handle_;
        other.handle_ = 0;
    }
    return *this;
}

Resource Resource::adopt(uint32_t handle) noexcept
{
    Resource r;
    r.handle_ = handle;
    return r;
}

uint32_t Resource::handle() const noexcept
{
    return handle_;
}

Resource::operator bool() const noexcept
{
    return handle_ != 0;
}

uint32_t Resource::len() const noexcept
{
    return handle_ == 0 ? 0 : wac_sdk_resource_len(handle_);
}

std::string Resource::read() const
{
    uint32_t n = len();
    if (n == 0) {
        return std::string();
    }
    std::string out(static_cast<std::size_t>(n), '\0');
    wac_sdk_resource_read(handle_, &out[0]);
    return out;
}

uint32_t Resource::release() noexcept
{
    uint32_t h = handle_;
    handle_ = 0;
    return h;
}

void Resource::reset() noexcept
{
    if (handle_ != 0) {
        wac_sdk_resource_drop(handle_);
        handle_ = 0;
    }
}

ServiceHandle::ServiceHandle() noexcept : handle_(0) {}

ServiceHandle::ServiceHandle(uint32_t handle) noexcept : handle_(handle) {}

uint32_t ServiceHandle::handle() const noexcept
{
    return handle_;
}

ServiceHandle::operator bool() const noexcept
{
    return handle_ != 0;
}

void Wac::log(std::string_view msg)
{
    wac_sdk_log(detail::data_or_empty(msg), detail::len_of(msg));
}

ServiceHandle Wac::provide(std::string_view name, std::string_view export_fn)
{
    return ServiceHandle(wac_sdk_provide(detail::data_or_empty(name),
                                         detail::len_of(name),
                                         detail::data_or_empty(export_fn),
                                         detail::len_of(export_fn)));
}

ServiceHandle Wac::get(std::string_view name)
{
    return ServiceHandle(wac_sdk_get(detail::data_or_empty(name),
                                     detail::len_of(name)));
}

Resource Wac::call(const ServiceHandle &service, const Resource &arg)
{
    return Resource::adopt(wac_sdk_call(service.handle(), arg.handle()));
}

uint32_t Wac::effect(std::string_view export_fn)
{
    return wac_sdk_effect(detail::data_or_empty(export_fn),
                          detail::len_of(export_fn));
}

uint32_t Wac::on(std::string_view event, std::string_view handler)
{
    return wac_sdk_on(detail::data_or_empty(event), detail::len_of(event),
                      detail::data_or_empty(handler), detail::len_of(handler));
}

void Wac::emit(std::string_view event, const Resource &arg)
{
    wac_sdk_emit(detail::data_or_empty(event), detail::len_of(event), arg.handle());
}

Resource Wac::resource(std::string_view text)
{
    return Resource(text);
}

uint32_t Wac::ring_write(std::string_view data)
{
    return wac_sdk_ring_write(detail::data_or_empty(data), detail::len_of(data));
}

uint32_t Wac::ring_read(char *out_ptr, uint32_t max)
{
    return wac_sdk_ring_read(out_ptr, max);
}

} /* namespace wac */
