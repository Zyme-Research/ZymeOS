//! The level's PBR maps, embedded from `textures/` (the same files the
//! JavaScript build serves from `public/textures/`), so the binary is self-contained.

use gallery_render::LevelMaps;

/// Wood floor (AmbientCG Planks034B) and plaster wall (Plaster002), 1024².
pub const LEVEL_MAPS: LevelMaps<'static> = LevelMaps {
    floor_color: include_bytes!("../textures/Planks034B/Color.jpg"),
    floor_normal: include_bytes!("../textures/Planks034B/NormalGL.jpg"),
    floor_roughness: include_bytes!("../textures/Planks034B/Roughness.jpg"),
    floor_ao: include_bytes!("../textures/Planks034B/AmbientOcclusion.jpg"),
    wall_color: include_bytes!("../textures/Plaster002/Color.jpg"),
    wall_normal: include_bytes!("../textures/Plaster002/NormalGL.jpg"),
    wall_roughness: include_bytes!("../textures/Plaster002/Roughness.jpg"),
};
