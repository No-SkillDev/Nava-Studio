//! Source-only sample change detection. GPL-2.0-or-later.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_alpha_and_minor_noise_do_not_count() {
        let mut a = [0u8; 16];
        let mut b = [0u8; 32];
        b[3] = 255;
        b[8] = 245;
        b[16] = 4;
        assert!(!update(&mut a, &b, 8, 2, 16));
        b[0] = 180;
        b[16] = 155;
        assert!(update(&mut a, &b, 8, 2, 16));
    }
    #[test]
    fn invalid_sample_is_never_motion() {
        assert!(!update(&mut [1; 16], &[255; 16], 16, 1, 8));
        assert!(!update(&mut [], &[], 8, 1, 8));
    }
}

const WIDTH: usize = 64;
const HEIGHT: usize = 36;
const ROW: usize = WIDTH * 4;
const BYTES: usize = HEIGHT * ROW;

// Compare while packing a mapped GPU surface directly into persistent storage.
// No second 9 KiB scratch copy. Ignore alpha and row padding.
fn update(prev: &mut [u8], cur: &[u8], row: usize, height: usize, pitch: usize) -> bool {
    if row == 0 || pitch < row || height > prev.len() / row || height > cur.len() / pitch {
        return false;
    }
    let mut different = 0;
    for (old, new) in prev
        .chunks_exact_mut(row)
        .zip(cur.chunks_exact(pitch))
        .take(height)
    {
        if different < 2 {
            for (x, y) in old.chunks_exact(4).zip(new.chunks_exact(4)) {
                if x.iter().zip(y).take(3).any(|(u, v)| u.abs_diff(*v) > 12) {
                    different += 1;
                    if different == 2 {
                        break;
                    }
                }
            }
        }
        for (dst, src) in old.iter_mut().zip(new) {
            *dst = *src;
        }
    }
    different >= 2
}
fn observe(prev: &mut [u8; BYTES], cur: &[u8], pitch: usize) -> bool {
    update(prev, cur, ROW, HEIGHT, pitch)
}
// Read back after a short GPU grace period. Anchor both deadlines to the
// submission, so reading the result never adds a second sampling interval.
fn next_due(submitted: u64, pending: bool, streak: u8, candidate: bool) -> u64 {
    submitted.saturating_add(if pending {
        50_000_000
    } else {
        interval(streak, candidate)
    })
}
fn interval(streak: u8, candidate: bool) -> u64 {
    if candidate {
        120_000_000
    } else if streak >= 4 {
        480_000_000
    } else {
        240_000_000
    }
}
/// Called on the graphics thread only. C owns the packed previous buffer and
/// a D3D surface mapped for 36 rows. No pointer outlives the mapping.
#[no_mangle]
pub unsafe extern "C" fn nava_observe(prev: *mut [u8; BYTES], src: *const u8, pitch: u32) -> bool {
    if prev.is_null() || src.is_null() || !(ROW..=1 << 20).contains(&(pitch as usize)) {
        return false;
    }
    let pitch = pitch as usize;
    observe(
        &mut *prev,
        core::slice::from_raw_parts(src, pitch * HEIGHT),
        pitch,
    )
}
#[no_mangle]
pub extern "C" fn nava_probe_due(
    submitted: u64,
    pending: bool,
    streak: u8,
    candidate: bool,
) -> u64 {
    next_due(submitted, pending, streak, candidate)
}
#[cfg(test)]
mod probe_tests {
    use super::*;
    #[test]
    fn pitched_readback_updates_only_visible_pixels() {
        let mut prev = [0; BYTES];
        let mut mapped = [0u8; (ROW + 16) * HEIGHT];
        mapped[ROW] = 99;
        assert!(!observe(&mut prev, &mapped, ROW + 16));
        assert_eq!(prev[ROW], 0);
        mapped[0] = 155;
        mapped[ROW + 16] = 200;
        assert!(observe(&mut prev, &mapped, ROW + 16));
        assert_eq!(prev[ROW], 200);
        assert!(!observe(&mut prev, &mapped, ROW + 16));
        assert!(!observe(&mut prev, &mapped[..10], ROW + 16));
        assert_eq!(prev[ROW], 200);
    }
    #[test]
    fn sample_slows_only_after_real_motion() {
        assert_eq!(interval(0, false), 240_000_000);
        assert_eq!(interval(4, false), 480_000_000);
        assert_eq!(interval(4, true), 120_000_000);
    }
    #[test]
    fn readback_comes_before_resampling_and_never_on_submission_tick() {
        let start = 1_000_000_000;
        assert_eq!(next_due(start, true, 4, false), start + 50_000_000);
        assert!(next_due(start, true, 0, true) < next_due(start, false, 0, true));
        assert_eq!(next_due(start, false, 0, false), start + 240_000_000);
        assert_eq!(next_due(start, false, 4, false), start + 480_000_000);
        assert_eq!(next_due(u64::MAX, true, 0, true), u64::MAX);
    }
}
