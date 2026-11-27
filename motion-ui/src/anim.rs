//! Small animation helpers shared by the Motion apps. Apps route every
//! animation through these so the reduced-motion setting can switch them
//! all off in one place.

/// How quickly smoothed values (selection highlight, panel height) catch up.
/// Higher is snappier; 18 settles in roughly 0.2 s.
pub const FOLLOW_SPEED: f32 = 18.0;

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Back-out easing: overshoots a touch, then settles. Gives open animations a soft "pop".
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.20158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Progress (0..1) of an animation that started at `since` and lasts `secs`.
/// Always 1 when motion is reduced.
pub fn progress(now: f64, since: f64, secs: f64, reduced: bool) -> f32 {
    if reduced || secs <= 0.0 {
        return 1.0;
    }
    (((now - since) / secs) as f32).clamp(0.0, 1.0)
}

/// A value that glides smoothly towards a target.
#[derive(Default)]
pub struct Follow {
    pub value: f32,
    initialised: bool,
}

impl Follow {
    /// Jump straight to `target` (no animation).
    pub fn snap(&mut self, target: f32) {
        self.value = target;
        self.initialised = true;
    }

    /// Moves towards `target`. Returns true while still moving (keep repainting).
    pub fn update(&mut self, target: f32, dt: f32, reduced: bool) -> bool {
        if !self.initialised || reduced {
            self.snap(target);
            return false;
        }
        let k = 1.0 - (-FOLLOW_SPEED * dt).exp();
        self.value += (target - self.value) * k;
        if (target - self.value).abs() < 0.3 {
            self.value = target;
            false
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_hit_their_ends() {
        for f in [ease_out_cubic, ease_in_cubic, ease_in_out_cubic, ease_out_back] {
            assert!(f(0.0).abs() < 1e-5);
            assert!((f(1.0) - 1.0).abs() < 1e-5);
        }
        assert_eq!(progress(5.0, 0.0, 1.0, false), 1.0);
        assert_eq!(progress(0.0, 0.0, 1.0, true), 1.0);
        assert!((progress(0.5, 0.0, 1.0, false) - 0.5).abs() < 1e-5);
    }
}
