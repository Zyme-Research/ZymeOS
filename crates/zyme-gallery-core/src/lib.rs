//! zymeGallery core: level, player, physics, canvases and saved state.
//!
//! No window, no GPU, no disk. Input arrives as an [`Input`] per frame; output
//! is a [`Scene`] to draw plus [`Event`]s. Pictures and saved state come
//! through the [`PictureSource`] and [`StateStore`] traits.

pub mod canvas;
pub mod exhibition;
#[cfg(test)]
mod exhibition_tests;
pub mod gallery;
pub mod grab;
pub mod input;
#[cfg(test)]
mod interaction_tests;
pub mod level;
pub mod lod;
#[cfg(test)]
mod persistence_tests;
pub mod physics;
pub mod piles;
pub mod player;
pub mod rng;
pub mod scene;
pub mod source;
#[cfg(test)]
mod space_tests;
pub mod state;
pub mod view;
#[cfg(test)]
mod view_tests;

pub use exhibition::Exhibition;
pub use gallery::Gallery;
pub use input::Input;
pub use level::HangPose;
pub use level::{Level, Space};
pub use scene::{Camera, CanvasInstance, CanvasKey, Event, FrameStats, Ghost, Hint, Scene, Tier};
pub use source::{
    MemoryStore, Picture, PictureChange, PictureId, PictureSource, SourceError, StateStore,
};
pub use view::HungPicture;
