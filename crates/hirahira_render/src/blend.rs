//! The blends the drawings share: a value between two, a colour tinted by another.

/// A value between `low` and `high`: `t` goes from 0 to 1.
pub(crate) fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

/// The colour `left` tinted by `right`, channel by channel.
pub(crate) fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}
