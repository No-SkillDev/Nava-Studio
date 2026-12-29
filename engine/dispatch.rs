//! Frame work selection for the single Nava canvas. GPL-2.0-or-later.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_current_fully_converted_still_can_be_reused() {
        assert_eq!(choose(0, 0, true, true), DRAW);
        assert_eq!(choose(3, 3, false, true), DRAW);
        assert_eq!(choose(3, 3, true, false), PRIME);
        assert_eq!(choose(3, 1, true, true), PRIME);
        assert_eq!(choose(3, 3, true, true), REUSE);
        assert_eq!(choose(4, 3, true, true), DRAW);
    }
    #[test]
    fn disabling_or_replacing_scenes_never_reuses_previous_pixels() {
        nava_set_still(true);
        assert_eq!(nava_render_plan(true, false), PRIME);
        assert_eq!(nava_render_plan(true, true), REUSE);
        nava_set_still(false);
        assert_eq!(nava_render_plan(true, true), DRAW);
        nava_set_still(true);
        assert_eq!(nava_render_plan(true, true), PRIME);
        assert_eq!(nava_render_plan(false, true), DRAW);
        assert_eq!(nava_render_plan(true, true), PRIME);
        nava_set_still(false);
    }
    #[test]
    fn preview_timing_does_not_change_encoded_cadence() {
        let mut clock;
        for hz in [24, 30, 48, 60, 90, 120, 144, 165, 240] {
            clock = 0;
            let period = 1_000_000_000 / hz;
            let n = (0..hz * 10)
                .filter(|_| preview_tick(&mut clock, period))
                .count();
            assert!(
                n.abs_diff(hz.min(60) as usize * 10) <= 1,
                "hz={hz}, frames={n}"
            );
        }
        assert!(preview_tick(&mut 0, 0));
    }
}

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
const DRAW: u8 = 0;
const PRIME: u8 = 1;
const REUSE: u8 = 2;
// Even generations are always dynamic. The client disarms the previous
// generation before replacing channel 0, including during shutdown.
static SCENE: AtomicU64 = AtomicU64::new(0);
static CACHED: AtomicU64 = AtomicU64::new(0);
static REUSED: AtomicU32 = AtomicU32::new(0);
static PREVIEW: AtomicBool = AtomicBool::new(false);
static PHASE: AtomicU64 = AtomicU64::new(0);
#[no_mangle]
pub extern "C" fn nava_set_still(still: bool) {
    let epoch = SCENE.load(Ordering::Relaxed) & !1;
    SCENE.store(epoch.wrapping_add(2) | u64::from(still), Ordering::Release);
}
fn choose(scene: u64, cached: u64, eligible: bool, valid: bool) -> u8 {
    if !eligible || scene & 1 == 0 {
        DRAW
    } else if valid && cached == scene {
        REUSE
    } else {
        PRIME
    }
}
// Only the video thread may update the cached generation. The D3D texture
// remains owned by libobs, which invalidates it on every video reset.
#[no_mangle]
pub extern "C" fn nava_render_plan(eligible: bool, valid: bool) -> u8 {
    let scene = SCENE.load(Ordering::Acquire);
    let cached = CACHED.load(Ordering::Relaxed);
    let action = choose(scene, cached, eligible, valid);
    let generation = if action == DRAW { 0 } else { scene };
    if cached != generation {
        CACHED.store(generation, Ordering::Relaxed)
    }
    if action == REUSE {
        REUSED.fetch_add(1, Ordering::Relaxed);
    }
    action
}
#[no_mangle]
pub extern "C" fn nava_reused_frames() -> u32 {
    REUSED.load(Ordering::Relaxed)
}
#[no_mangle]
pub extern "C" fn nava_set_preview(enabled: bool) {
    PREVIEW.store(enabled, Ordering::Release);
}
// A rational accumulator avoids reducing a 90 Hz preview to 45 Hz. No
// presentation decisions affect the capture, conversion or encoder clock.
fn preview_tick(phase: &mut u64, period: u64) -> bool {
    if period == 0 || period >= 1_000_000_000 / 60 {
        *phase = 0;
        return true;
    }
    *phase += period * 60;
    if *phase >= 1_000_000_000 {
        *phase -= 1_000_000_000;
        true
    } else {
        false
    }
}
#[no_mangle]
pub extern "C" fn nava_preview_due(period: u64) -> bool {
    if !PREVIEW.load(Ordering::Acquire) {
        return false;
    }
    let mut phase = PHASE.load(Ordering::Relaxed);
    let due = preview_tick(&mut phase, period);
    PHASE.store(phase, Ordering::Relaxed);
    due
}
