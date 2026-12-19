// visf-vise-bridge: VISE plugin that runs VISF's script-thread work from VISE's script tick.
//
// Part of a modified fork of VISF (GPL-3.0-or-later, original by fxceless). Not upstream.
// Uses the VISE SDK headers (MIT, letilav0).
//
// Why: upstream VISF detours the game's natives-lock release (0x04D9DAB0) to get onto the
// script thread. VISE byte-checks and calls that same function, and the detour hangs the game
// with VISE loaded (fxceless/VISF#11). In VISE mode VISF skips that detour, and this plugin
// calls VISF's exported `visf_vise_bridge_tick` once per VISE tick instead.
//
// Install: copy visf-vise-bridge.asi into VISE's plugins\ folder, and create an empty file
// named visf-vise-compat.txt in the game folder (beside intimacy-keys.ini).

#include <vise.hpp>

#include <string_view>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#endif

namespace {

using BridgeTickFn = void (*)();

struct BridgeState {
    vise::Host host{nullptr};
    vise_handle_t tick_handle{};
    BridgeTickFn visf_tick = nullptr;
    double since_lookup = 1e9;
    bool logged_missing = false;
};

BridgeState g_state{};

BridgeTickFn find_visf() noexcept
{
#ifdef _WIN32
    // VISF's payload DLL is bbc_mods.dll (payload/Cargo.toml [lib] name).
    const HMODULE visf = ::GetModuleHandleW(L"bbc_mods.dll");
    if (!visf)
        return nullptr;
    return reinterpret_cast<BridgeTickFn>(::GetProcAddress(visf, "visf_vise_bridge_tick"));
#else
    return nullptr;
#endif
}

void VISE_CALL on_tick(void* /*user*/, double dt_seconds)
{
    try {
        if (!g_state.visf_tick) {
            // VISF may load after VISE: look again every 2 seconds, without spamming the log.
            g_state.since_lookup += dt_seconds;
            if (g_state.since_lookup < 2.0)
                return;
            g_state.since_lookup = 0.0;
            g_state.visf_tick = find_visf();
            if (g_state.visf_tick) {
                g_state.host.log(VISE_LOG_INFO, "visf-vise-bridge: found VISF, running its script pump each tick");
            } else if (!g_state.logged_missing) {
                g_state.logged_missing = true;
                g_state.host.log(VISE_LOG_WARN,
                                 "visf-vise-bridge: bbc_mods.dll (VISF) not loaded yet, will keep checking");
                return;
            } else {
                return;
            }
        }
        g_state.visf_tick();
    } catch (...) {
        // Never let C++ exceptions cross the VISE C ABI.
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    try {
        const vise::Host api(host);
        if (const auto status = api.check(); status != VISE_OK)
            return status;
        if (g_state.host)
            return VISE_ERR_ALREADY_REGISTERED;
        if (!api.has_capability("script_tick"))
            return VISE_ERR_NOT_SUPPORTED;
        if (const auto status = vise::fill_info(info, "visf-vise-bridge", "0.1.0", "VISF fork");
            status != VISE_OK)
            return status;

        g_state = BridgeState{};
        g_state.host = api;
        vise_handle_t handle{};
        if (const auto status = api.register_tick(&on_tick, nullptr, &handle); status != VISE_OK) {
            g_state = BridgeState{};
            return status;
        }
        g_state.tick_handle = handle;
        api.log(VISE_LOG_INFO, "visf-vise-bridge: registered script tick");
        return VISE_OK;
    } catch (...) {
        g_state = BridgeState{};
        return VISE_ERR_INTERNAL;
    }
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    try {
        if (!g_state.host || g_state.host.get() != host)
            return;
        if (vise_handle_valid(g_state.tick_handle))
            (void)g_state.host.unregister_tick(g_state.tick_handle);
        g_state = BridgeState{};
    } catch (...) {
        g_state = BridgeState{};
    }
}
