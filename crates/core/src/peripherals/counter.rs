//! Up-counter arithmetic shared by the 8- and 16-bit timers.
//!
//! An AVR timer counts `0..=top` and wraps to 0. If TOP is lowered below the
//! current count (e.g. a sketch rewrites OCRnA in CTC mode), the counter no
//! longer matches TOP on this lap: it keeps counting up to MAX, wraps to 0,
//! and only then settles into the `0..=top` cycle. These helpers model that
//! so batched updates never underflow and never miss or invent a match.

/// Number of timer clocks from `old` until the counter next equals `target`,
/// or `None` if it never will.
///
/// A target equal to `old` is reached again one full lap later.
pub(crate) fn steps_to(old: u32, top: u32, max: u32, target: u32) -> Option<u32> {
    debug_assert!(top <= max && old <= max);
    if old <= top {
        if target > top {
            None
        } else if target > old {
            Some(target - old)
        } else {
            Some(top + 1 - old + target)
        }
    } else if target > old {
        // Still above TOP: values up to MAX are reachable once on this lap.
        Some(target - old)
    } else if target <= top {
        Some(max + 1 - old + target)
    } else {
        None
    }
}

/// How many times the counter equals `target` during the next `interval` clocks.
pub(crate) fn hits(old: u32, interval: u32, top: u32, max: u32, target: u32) -> u32 {
    match steps_to(old, top, max, target) {
        Some(steps) if interval >= steps => {
            if target > top {
                // Only reachable on the lap above TOP.
                1
            } else {
                1 + (interval - steps) / (top + 1)
            }
        }
        _ => 0,
    }
}

/// Advance the counter `interval` clocks. Returns the new count and how many
/// times it wrapped back to 0.
pub(crate) fn advance(old: u32, interval: u32, top: u32, max: u32) -> (u32, u32) {
    debug_assert!(top <= max && old <= max);
    let period = top + 1;
    if old <= top {
        let total = old as u64 + interval as u64;
        (
            (total % period as u64) as u32,
            (total / period as u64).min(u32::MAX as u64) as u32,
        )
    } else {
        let to_wrap = max + 1 - old;
        if interval < to_wrap {
            (old + interval, 0)
        } else {
            let rest = interval - to_wrap;
            (rest % period, 1 + rest / period)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Step one clock at a time and compare against the closed-form helpers.
    fn brute(old: u32, interval: u32, top: u32, max: u32, target: u32) -> (u32, u32, u32) {
        let (mut c, mut wraps, mut matches) = (old, 0, 0);
        for _ in 0..interval {
            c = if c == top || c == max { 0 } else { c + 1 };
            if c == 0 {
                wraps += 1;
            }
            if c == target {
                matches += 1;
            }
        }
        (c, wraps, matches)
    }

    #[test]
    fn matches_single_step_reference() {
        let max = 0xFF;
        for top in [0, 1, 7, 100, 0xFF] {
            for old in [0, 1, 6, 7, 8, 99, 100, 101, 200, 0xFE, 0xFF] {
                for target in [0, 1, 7, 50, 100, 150, 0xFF] {
                    for interval in [0, 1, 2, 7, 8, 9, 55, 56, 255, 256, 257, 600] {
                        let (c, w, m) = brute(old, interval, top, max, target);
                        let (nc, nw) = advance(old, interval, top, max);
                        assert_eq!((nc, nw), (c, w), "advance old={old} top={top} n={interval}");
                        assert_eq!(
                            hits(old, interval, top, max, target),
                            m,
                            "hits old={old} top={top} target={target} n={interval}"
                        );
                    }
                }
            }
        }
    }
}
