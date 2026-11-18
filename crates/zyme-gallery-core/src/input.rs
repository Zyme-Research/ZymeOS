//! Input as plain data. The host fills one of these per frame.

/// One frame of input.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Input {
    /// Forward (+1) / back (−1). W and S.
    pub move_forward: f32,
    /// Right (+1) / left (−1). D and A.
    pub move_right: f32,
    /// Pointer travel this frame, pixels. Used only while `captured`.
    pub look_dx: f32,
    pub look_dy: f32,
    /// Jump is held.
    pub jump: bool,
    /// The primary button was pressed this frame. Used only while `captured`.
    pub interact: bool,
    /// Wheel travel this frame in DOM `deltaY` units (a notch is about ±100,
    /// negative is away from the user). Used only while `captured`.
    pub scroll: f32,
    /// The host holds the pointer (pointer lock). Look, click, scroll and the
    /// hint are live only while this is true; movement keys always are.
    pub captured: bool,
}
