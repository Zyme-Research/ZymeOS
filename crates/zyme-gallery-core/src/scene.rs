//! What a frame looks like, as plain data for a renderer, plus the events and
//! the hint a host reacts to.

use glam::{Mat4, Quat, Vec3};

use crate::source::{Picture, PictureId, SourceError};

/// Vertical field of view, degrees.
pub const CAMERA_FOV_Y_DEG: f32 = 75.0;
pub const CAMERA_NEAR: f32 = 0.1;
pub const CAMERA_FAR: f32 = 500.0;
/// Clear colour `#0b0d10`, sRGB bytes.
pub const BACKGROUND_SRGB: [u8; 3] = [0x0b, 0x0d, 0x10];

/// Colour of the wall-placement ghost, `0x66ccff`, sRGB bytes.
pub const GHOST_COLOR_SRGB: [u8; 3] = [0x66, 0xcc, 0xff];
pub const GHOST_OPACITY: f32 = 0.35;

/// The camera a frame is drawn from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Camera {
    /// World → view.
    pub fn view(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position).inverse()
    }

    /// View → clip, right-handed, depth 0..1.
    pub fn projection(&self, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective(
            CAMERA_FOV_Y_DEG.to_radians(),
            aspect,
            CAMERA_NEAR,
            CAMERA_FAR,
        )
    }

    /// Unit view direction.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }
}

/// Stable handle of one canvas for as long as it exists. Never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CanvasKey(pub u32);

/// Which texture tier a canvas front is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    /// 256 px longest edge, always resident.
    Thumb,
    /// 1024 px longest edge, streamed to the nearest canvases.
    Full,
}

/// One canvas to draw: a box of `size` centred at `position`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasInstance {
    pub key: CanvasKey,
    pub position: Vec3,
    pub rotation: Quat,
    /// Width, height, depth in metres, scale already applied.
    pub size: Vec3,
    pub tier: Tier,
}

/// The wall-placement preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ghost {
    pub position: Vec3,
    pub rotation: Quat,
    pub size: Vec3,
}

/// A frame to draw. The static level comes from [`crate::Level`].
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    pub camera: Camera,
    pub canvases: &'a [CanvasInstance],
    pub ghost: Option<Ghost>,
}

/// What a click would do right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    PickUp,
    TakeDownOrResize,
    Hang,
    Drop,
    /// View-only mode: a click activates the picture under the crosshair.
    Activate,
}

impl Hint {
    /// The line the JavaScript HUD shows.
    pub fn text(self) -> &'static str {
        match self {
            Self::PickUp => "click to pick up",
            Self::TakeDownOrResize => "click to take down · scroll to resize",
            Self::Hang => "click to hang",
            Self::Drop => "click to drop",
            Self::Activate => "click to view",
        }
    }
}

/// Something that happened this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A canvas exists now. A renderer loads its thumbnail.
    PictureAdded { key: CanvasKey, picture: Picture },
    /// A canvas is gone. A renderer frees its textures.
    PictureRemoved { key: CanvasKey, id: PictureId },
    /// Start fetching and decoding the full tier, then call
    /// `Gallery::full_decoded`.
    LoadFull(CanvasKey),
    /// Upload the decoded full tier to the GPU now (at most one per frame).
    UploadFull(CanvasKey),
    /// Drop the full tier, decoded or uploaded.
    FreeFull(CanvasKey),
    /// A canvas was picked up, dropped, hung, taken down or resized, or the
    /// set of canvases changed. The saved state follows these.
    LayoutChanged,
    /// The state store refused a save. The room carries on; the next change
    /// tries again.
    SaveFailed(SourceError),
    /// View-only mode: the picture the player stands in front of changed.
    StandingInFront(Option<PictureId>),
    /// View-only mode: the player clicked this picture.
    Activated(PictureId),
}

/// Counters for an instrumentation overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Physics sub-steps run this frame.
    pub substeps: u32,
    pub canvases: usize,
    pub awake_bodies: usize,
}
