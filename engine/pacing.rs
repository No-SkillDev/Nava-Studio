//! Nava Engine frame pacing for libobs 33.0.3 on Windows x64.
//! GPL-2.0-or-later. The graphics thread owns the timer for its lifetime.
#![cfg_attr(not(test), no_std)]
mod dispatch;
mod motion;
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
type Handle = *mut c_void;
const HIGH_RESOLUTION: u32 = 2;
const TIMER_MODIFY_AND_WAIT: u32 = 0x0010_0002;
static WAITS: AtomicU32 = AtomicU32::new(0);

#[link(name = "kernel32")]
extern "system" {
    fn CreateWaitableTimerExW(attrs: Handle, name: *const u16, flags: u32, access: u32) -> Handle;
    fn SetWaitableTimer(
        timer: Handle,
        due: *const i64,
        period: i32,
        cb: Handle,
        arg: Handle,
        resume: i32,
    ) -> i32;
    fn WaitForSingleObject(timer: Handle, timeout_ms: u32) -> u32;
    fn CloseHandle(timer: Handle) -> i32;
}
#[no_mangle]
pub extern "C" fn nava_engine_id() -> *const u8 {
    c"Nava Engine 3.1 / libobs 33.0.3".as_ptr().cast()
}
#[no_mangle]
pub extern "C" fn nava_timer_waits() -> u32 {
    WAITS.load(Ordering::Relaxed)
}
#[no_mangle]
pub extern "C" fn nava_timer_open() -> Handle {
    unsafe {
        CreateWaitableTimerExW(
            ptr::null_mut(),
            ptr::null(),
            HIGH_RESOLUTION,
            TIMER_MODIFY_AND_WAIT,
        )
    }
}
#[no_mangle]
pub unsafe extern "C" fn nava_timer_close(timer: Handle) {
    if !timer.is_null() {
        CloseHandle(timer);
    }
}
#[test]
fn pacing_handles_late_frames_and_unreasonable_deadlines() {
    assert_eq!(deadline(30, 40), None);
    assert_eq!(deadline(500_000, 0), None);
    assert_eq!(deadline(u64::MAX, 0), None);
    assert_eq!(deadline(17_000_000, 1_000_000), Some(-159_000));
    assert_eq!(deadline(200_000_000, 0), Some(-1_999_000));
}
#[test]
fn missing_timer_can_always_fall_back() {
    unsafe {
        assert!(!nava_timer_wait(ptr::null_mut(), 50_000_000, 1));
    }
}

// Leave the final 100 microseconds to the original precise clock.
// Never block on an anomalous deadline or a late frame.
fn deadline(target: u64, now: u64) -> Option<i64> {
    let remaining = target.saturating_sub(now);
    if !(1_000_000..=250_000_000).contains(&remaining) {
        return None;
    }
    Some(-(((remaining - 100_000) / 100) as i64))
}
#[no_mangle]
pub unsafe extern "C" fn nava_timer_wait(timer: Handle, target: u64, now: u64) -> bool {
    if timer.is_null() {
        return false;
    }
    let Some(due) = deadline(target, now) else {
        return false;
    };
    if SetWaitableTimer(timer, &due, 0, ptr::null_mut(), ptr::null_mut(), 0) == 0 {
        return false;
    }
    if WaitForSingleObject(timer, ((-due) as u32) / 10_000 + 3) != 0 {
        return false;
    }
    WAITS.fetch_add(1, Ordering::Relaxed);
    true
}

#[test]
fn due_frames_do_not_discard_delayed_intervals() {
    assert_eq!(frame_count(10, 9, 10), 1);
    assert_eq!(frame_count(10, 29, 10), 1);
    assert_eq!(frame_count(10, 30, 10), 2);
    assert_eq!(frame_count(10, 71, 10), 6);
    assert_eq!(frame_count(10, u64::MAX, 0), 1);
}

// Keep the media time on the original frame grid. Never move it backwards.
// An OS wake-up that missed several deadlines must be accounted for once.
#[no_mangle]
pub extern "C" fn frame_count(previous: u64, now: u64, period: u64) -> u32 {
    now.saturating_sub(previous)
        .checked_div(period)
        .unwrap_or(1)
        .clamp(1, i32::MAX as u64) as u32
}
