/// The strips along the edges of the window where the system draws over the picture, or where a
/// finger is the system's: on a phone the clock, the camera and the home bar. In pixels. The
/// picture goes under them; what must be read or touched stays inside.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// The strip on the left.
    pub left: f32,
    /// The strip at the top.
    pub top: f32,
    /// The strip on the right.
    pub right: f32,
    /// The strip at the bottom.
    pub bottom: f32,
}

impl Insets {
    /// The whole window is free, as on a computer.
    pub const NONE: Self = Self { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };
}
