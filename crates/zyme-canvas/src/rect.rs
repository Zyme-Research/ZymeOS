//! Rectangles of changed pixels, so only what a gesture touched is redrawn.

/// A half-open rectangle in pixels: `x0..x1`, `y0..y1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn sized(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect { x0: x, y0: y, x1: x.saturating_add_unsigned(width), y1: y.saturating_add_unsigned(height) }
    }

    /// The pixels a circle of radius `r` at (`cx`, `cy`) can touch.
    pub(crate) fn around(cx: f32, cy: f32, r: f32) -> Rect {
        Rect {
            x0: (cx - r).floor() as i32,
            y0: (cy - r).floor() as i32,
            x1: (cx + r).ceil() as i32 + 1,
            y1: (cy + r).ceil() as i32 + 1,
        }
    }

    /// Width and height; 0 each way when empty.
    pub(crate) fn size(self) -> (u32, u32) {
        if self.is_empty() { (0, 0) } else { ((self.x1 - self.x0) as u32, (self.y1 - self.y0) as u32) }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn union(self, other: Rect) -> Rect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Rect {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// The part both cover; empty (`is_empty`) if they don't meet.
    pub(crate) fn intersect(self, other: Rect) -> Rect {
        Rect {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    /// The bounding box of what `self` covers and `other` doesn't: empty if
    /// `other` covers all of it.
    pub(crate) fn minus(self, other: Rect) -> Rect {
        if self.is_empty() {
            return self;
        }
        let (y0, y1) = (self.y0.max(other.y0), self.y1.min(other.y1));
        [
            Rect { y1: self.y1.min(other.y0), ..self },
            Rect { y0: self.y0.max(other.y1), ..self },
            Rect { x0: self.x0, y0, x1: self.x1.min(other.x0), y1 },
            Rect { x0: self.x0.max(other.x1), y0, x1: self.x1, y1 },
        ]
        .into_iter()
        .fold(Rect::sized(0, 0, 0, 0), Rect::union)
    }

    /// Grown by `by` pixels on every side; an empty one stays empty.
    pub(crate) fn grown(self, by: i32) -> Rect {
        if self.is_empty() || by <= 0 {
            return self;
        }
        Rect {
            x0: self.x0.saturating_sub(by),
            y0: self.y0.saturating_sub(by),
            x1: self.x1.saturating_add(by),
            y1: self.y1.saturating_add(by),
        }
    }

    pub(crate) fn offset(self, dx: i32, dy: i32) -> Rect {
        Rect { x0: self.x0 + dx, y0: self.y0 + dy, x1: self.x1 + dx, y1: self.y1 + dy }
    }

    /// The part inside an image `width` × `height`.
    pub(crate) fn clip(self, width: u32, height: u32) -> Rect {
        let (width, height) = (i32::try_from(width).unwrap_or(i32::MAX), i32::try_from(height).unwrap_or(i32::MAX));
        Rect { x0: self.x0.max(0), y0: self.y0.max(0), x1: self.x1.min(width), y1: self.y1.min(height) }
    }
}
