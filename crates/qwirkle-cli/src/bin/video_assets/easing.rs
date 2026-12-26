//! Easing curves and normalized segment helpers for smooth motion graphics.

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Normalized clamped progress in `[0, 1]` over `[t0, t1]`.
pub fn seg(t: f32, t0: f32, t1: f32) -> f32 {
    if t1 <= t0 {
        return if t >= t0 { 1.0 } else { 0.0 };
    }
    clamp01((t - t0) / (t1 - t0))
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let x = 1.0 - clamp01(t);
    1.0 - x * x * x
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let x = clamp01(t);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) * 0.5
    }
}

pub fn ease_out_back(t: f32, overshoot: f32) -> f32 {
    let x = clamp01(t);
    let c3 = overshoot + 1.0;
    let p = x - 1.0;
    1.0 + c3 * p * p * p + overshoot * p * p
}

/// Crisp damped spring-like scale pop from 0 -> 1.12 -> 1.0.
pub fn spring_pop(t: f32) -> f32 {
    let x = clamp01(t);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    ease_out_back(x, 1.45).max(0.0)
}
