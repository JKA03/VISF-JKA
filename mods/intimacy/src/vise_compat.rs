//! [fork change] VISE compatibility mode. Not part of upstream VISF.
//!
//! Upstream VISF detours `RVA_UNLOCK` (`0x04D9_DAB0`, the script natives-lock release) and runs its
//! script-thread work there. VISE byte-checks and calls that same function itself, and a tester
//! found the detour hangs the game when VISE is loaded (fxceless/VISF#11).
//!
//! In VISE mode:
//! - `install` skips the `RVA_UNLOCK` detour, so the function stays untouched for VISE.
//! - The companion VISE plugin (`tools/visf-vise-bridge`) calls the exported
//!   `visf_vise_bridge_tick` from VISE's own script tick, which runs the same pumps that upstream
//!   ran inside the detour.
//!
//! VISE mode turns on when a file named `visf-vise-compat.txt` exists beside
//! `intimacy-keys.ini` (the game/launcher folder), or when the env var `VISF_VISE_COMPAT=1`.
//! Without the marker nothing changes from upstream.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ENABLED: OnceLock<bool> = OnceLock::new();
static FIRST_FRAME_MS: AtomicU64 = AtomicU64::new(0);
static LAST_BRIDGE_MS: AtomicU64 = AtomicU64::new(0);
static BRIDGE_TICKS: AtomicU64 = AtomicU64::new(0);
static LOGGED_HANDLER: AtomicBool = AtomicBool::new(false);
static WARNED_NO_BRIDGE: AtomicBool = AtomicBool::new(false);

pub const MARKER_FILE: &str = "visf-vise-compat.txt";
const NO_BRIDGE_WARN_AFTER_MS: u64 = 20_000;

/// True when VISE mode is on (cached after the first check).
pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let env_on = std::env::var("VISF_VISE_COMPAT").is_ok_and(|v| v.trim() == "1");
        let marker = crate::keybinds::ini_path()
            .and_then(|p| p.parent().map(|d| d.join(MARKER_FILE)))
            .filter(|p| p.is_file());
        let on = env_on || marker.is_some();
        if on {
            tracing::info!(
                "intimacy[vise]: VISE compatibility mode ON (env={env_on}, marker={})",
                marker.map(|p| p.display().to_string()).unwrap_or_else(|| "<none>".into())
            );
        }
        on
    })
}

/// Called by the VISE bridge plugin once per VISE script tick.
pub fn bridge_tick() {
    if !enabled() {
        return;
    }
    let now = crate::now_ms();
    if LAST_BRIDGE_MS.swap(now, Ordering::AcqRel) == 0 {
        tracing::info!("intimacy[vise]: bridge connected (first tick from VISE)");
    }
    BRIDGE_TICKS.fetch_add(1, Ordering::Relaxed);
    if !crate::undress::has_any_script_work() && LOGGED_HANDLER.load(Ordering::Relaxed) {
        return;
    }
    crate::undress::with_natives_lock(|| {
        if !LOGGED_HANDLER.swap(true, Ordering::Relaxed) {
            // Club / pole steps that load animations, cash effects and patron tasks only run when
            // this is true. If the log says `false`, those steps will silently not happen.
            let handler = unsafe { crate::rva::has_current_script_handler_locked() };
            tracing::info!("intimacy[vise]: script handler present on VISE tick = {handler}");
        }
        crate::undress::run_script_pumps_locked();
    });
}

/// Called every frame from `tick_frame`: warns once if VISE mode is on but no bridge ticks arrive.
pub fn check_bridge(now_ms: u64) {
    if !enabled() || WARNED_NO_BRIDGE.load(Ordering::Relaxed) {
        return;
    }
    let first = match FIRST_FRAME_MS.load(Ordering::Relaxed) {
        0 => {
            FIRST_FRAME_MS.store(now_ms, Ordering::Relaxed);
            now_ms
        }
        t => t,
    };
    if LAST_BRIDGE_MS.load(Ordering::Acquire) == 0
        && now_ms.saturating_sub(first) >= NO_BRIDGE_WARN_AFTER_MS
        && !WARNED_NO_BRIDGE.swap(true, Ordering::Relaxed)
    {
        tracing::warn!(
            "intimacy[vise]: VISE mode is ON but no bridge tick arrived in {}s. Is visf-vise-bridge.asi in VISE's plugins folder? Club and dance features will not work.",
            NO_BRIDGE_WARN_AFTER_MS / 1000
        );
        crate::undress::request_toast("VISF", "VISE mode on, but VISE bridge plugin not found", 6.0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn marker_name_is_stable() {
        assert_eq!(super::MARKER_FILE, "visf-vise-compat.txt");
    }
}
