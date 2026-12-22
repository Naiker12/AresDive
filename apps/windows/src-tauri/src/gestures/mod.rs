//! Local hand-gesture input adapter (disabled by default; no frames stored or sent).
//! Marks injected mouse events with `ARESDIVE_EXTRA_INFO` so `stop_hook.rs` does not
//! confuse them with physical user movement, and releases buttons on heartbeat timeout.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const HEARTBEAT_TIMEOUT_MS: u64 = 500;

static BUTTON_HELD: AtomicBool = AtomicBool::new(false);
static LAST_HEARTBEAT_MS: AtomicU64 = AtomicU64::new(0);

pub fn record_heartbeat(now_ms: u64) {
    LAST_HEARTBEAT_MS.store(now_ms, Ordering::SeqCst);
}

pub fn should_auto_release(now_ms: u64) -> bool {
    if !BUTTON_HELD.load(Ordering::SeqCst) {
        return false;
    }
    let last = LAST_HEARTBEAT_MS.load(Ordering::SeqCst);
    now_ms.saturating_sub(last) >= HEARTBEAT_TIMEOUT_MS
}

pub fn set_button_held(held: bool) {
    BUTTON_HELD.store(held, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_held_button_after_heartbeat_timeout() {
        record_heartbeat(1_000);
        set_button_held(true);
        assert!(!should_auto_release(1_200));
        assert!(should_auto_release(1_500));
        set_button_held(false);
        assert!(!should_auto_release(2_000));
    }
}
