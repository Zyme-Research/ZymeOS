//! Mesh building: a port of three.js r169 `BoxGeometry` and of the batching
//! in `src/level.js` and `src/lighting.js`.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use gallery_core::level::{ChunkKind, Level};
pub use gallery_core::level::{PANEL_DROP, PANEL_INSET};

use crate::lighting::bounce_strength;

/// Metres of world covered by one texture repeat on floors.
pub const FLOOR_TILE: f32 = 2.0;
/// Metres of world covered by one texture repeat on walls and the ceiling.
pub const WALL_TILE: f32 = 4.0;
/// Height of a row of a wall face (m). The panels' bounce on the level is
/// worked out at its vertices and interpolated ([533]); it changes most with
/// height (bright under the ceiling, dim at the foot), so a wall's faces are
/// cut into rows this tall or less: three on a 6 m wall, which shows no
/// banding, where 1 m rows cost a software rasteriser 5% of Low's frame.
/// Along a wall and across the floor it changes slowly enough for the boxes'
/// own corners.
pub const BOUNCE_STEP: f32 = 2.0;

/// A lit vertex. `tangent` and `bitangent` are the world directions of
/// increasing U and V; together with the normal they are exactly the frame
/// three's `getTangentFrame` derives from screen-space derivatives.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tangent: [f32; 3],
    pub bitangent: [f32; 3],
    /// The panels' bounce here, 0..1 (`lighting::bounce_strength`), on the
    /// level's floor and walls; 0 elsewhere.
    pub bounce: f32,
}

/// Indexed triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn triangle_count(&self) -> u32 {
        (self.indices.len() / 3) as u32
    }

    /// Append `other`, as `mergeGeometries` does.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }
}

/// One face of three's `BoxGeometry`: which axes U and V run along, their
/// signs, the normal axis, and its sign.
struct Face {
    u: usize,
    v: usize,
    w: usize,
    udir: f32,
    vdir: f32,
    wsign: f32,
}

/// Faces in three's order: +X, −X, +Y, −Y, +Z, −Z.
const FACES: [Face; 6] = [
    Face {
        u: 2,
        v: 1,
        w: 0,
        udir: -1.0,
        vdir: -1.0,
        wsign: 1.0,
    },
    Face {
        u: 2,
        v: 1,
        w: 0,
        udir: 1.0,
        vdir: -1.0,
        wsign: -1.0,
    },
    Face {
        u: 0,
        v: 2,
        w: 1,
        udir: 1.0,
        vdir: 1.0,
        wsign: 1.0,
    },
    Face {
        u: 0,
        v: 2,
        w: 1,
        udir: 1.0,
        vdir: -1.0,
        wsign: -1.0,
    },
    Face {
        u: 0,
        v: 1,
        w: 2,
        udir: 1.0,
        vdir: -1.0,
        wsign: 1.0,
    },
    Face {
        u: 0,
        v: 1,
        w: 2,
        udir: -1.0,
        vdir: -1.0,
        wsign: -1.0,
    },
];

/// Index of the +Z face, which carries the picture on a canvas.
pub const FRONT_FACE: usize = 4;

/// A `BoxGeometry(size)` centred on `center`. `uv_scale[face]` multiplies
/// that face's 0..1 UVs (the `applyBoxUV` tiling).
pub fn box_mesh(center: Vec3, size: Vec3, uv_scale: &[Vec2; 6]) -> Mesh {
    segmented_box_mesh(center, size, uv_scale, [false; 6])
}

/// [`box_mesh`] with each face marked in `rows` (three's order: +X, −X,
/// +Y, −Y, +Z, −Z) cut along its V side into rows no taller than
/// [`BOUNCE_STEP`] (three's `heightSegments`).
pub fn segmented_box_mesh(center: Vec3, size: Vec3, uv_scale: &[Vec2; 6], rows: [bool; 6]) -> Mesh {
    let mut mesh = Mesh::default();
    for ((face, scale), rows) in FACES.iter().zip(uv_scale).zip(rows) {
        let step = if rows { BOUNCE_STEP } else { f32::INFINITY };
        push_face(&mut mesh, face, center, size, *scale, step);
    }
    mesh
}

/// Which faces of a chunk are cut into rows: the upright ones of walls,
/// platforms and steps, whose V side is height. Slabs stay whole.
fn upright_faces(kind: ChunkKind) -> [bool; 6] {
    match kind {
        ChunkKind::Floor | ChunkKind::Ceiling => [false; 6],
        ChunkKind::Wall | ChunkKind::Trim | ChunkKind::Platform | ChunkKind::Step => {
            [true, true, false, false, true, true]
        }
    }
}

/// Cells along a side of `length` metres, none longer than `step`.
fn segments(length: f32, step: f32) -> u32 {
    ((length / step).ceil() as u32).max(1)
}

fn push_face(
    mesh: &mut Mesh,
    face: &Face,
    center: Vec3,
    size: Vec3,
    uv_scale: Vec2,
    row_step: f32,
) {
    let dims = size.to_array();
    let (width, height, depth) = (dims[face.u], dims[face.v], dims[face.w]);
    let (grid_x, grid_y) = (1, segments(height, row_step));
    let base = mesh.vertices.len() as u32;
    let mut normal = [0.0; 3];
    normal[face.w] = face.wsign;
    // U grows with ix, V shrinks with iy (uv.y = 1 - iy).
    let mut tangent = [0.0; 3];
    tangent[face.u] = face.udir;
    let mut bitangent = [0.0; 3];
    bitangent[face.v] = -face.vdir;
    for iy in 0..=grid_y {
        let fy = iy as f32 / grid_y as f32;
        let y = fy * height - height / 2.0;
        for ix in 0..=grid_x {
            let fx = ix as f32 / grid_x as f32;
            let x = fx * width - width / 2.0;
            let mut p = [0.0; 3];
            p[face.u] = x * face.udir;
            p[face.v] = y * face.vdir;
            p[face.w] = depth / 2.0 * face.wsign;
            mesh.vertices.push(Vertex {
                position: (Vec3::from_array(p) + center).to_array(),
                normal,
                uv: [fx * uv_scale.x, (1.0 - fy) * uv_scale.y],
                tangent,
                bitangent,
                bounce: 0.0,
            });
        }
    }
    // Per cell, as three: a, b (one row up), c, d (one column on); the
    // triangles (a, b, d), (b, c, d).
    let row = grid_x + 1;
    for iy in 0..grid_y {
        for ix in 0..grid_x {
            let a = base + ix + row * iy;
            let b = base + ix + row * (iy + 1);
            let c = base + ix + 1 + row * (iy + 1);
            let d = base + ix + 1 + row * iy;
            mesh.indices.extend([a, b, d, b, c, d]);
        }
    }
}

/// The UV scale `applyBoxUV` bakes into each face so one repeating texture
/// tiles at `tile` metres whatever the box size.
pub fn tiled_uv_scale(size: Vec3, tile: f32) -> [Vec2; 6] {
    let (sx, sy, sz) = (size.x / tile, size.y / tile, size.z / tile);
    [
        Vec2::new(sz, sy),
        Vec2::new(sz, sy),
        Vec2::new(sx, sz),
        Vec2::new(sx, sz),
        Vec2::new(sx, sy),
        Vec2::new(sx, sy),
    ]
}

/// The level's two batches: everything walked on, and walls plus ceiling.
pub struct LevelMeshes {
    pub floor: Mesh,
    pub walls: Mesh,
    pub panels: Mesh,
}

/// Bake every chunk into world space and merge per material; build the
/// ceiling's glowing panes (the room's cells split into panes, [535]).
pub fn level_meshes(level: &Level) -> LevelMeshes {
    let mut floor = Mesh::default();
    let mut walls = Mesh::default();
    // Freestanding walls first: drawn in front of the walls they hide, the
    // depth test spares those walls' hidden fragments, which a software
    // rasteriser would otherwise shade and throw away ([532]: the hall's
    // divider stands across the first view).
    let (round, inside) = level.chunks().split_at(level.freestanding_from());
    for chunk in inside.iter().chain(round) {
        let is_floor = matches!(
            chunk.kind,
            ChunkKind::Floor | ChunkKind::Platform | ChunkKind::Step
        );
        let tile = if is_floor { FLOOR_TILE } else { WALL_TILE };
        let uv = tiled_uv_scale(chunk.size, tile);
        let mesh = segmented_box_mesh(chunk.center, chunk.size, &uv, upright_faces(chunk.kind));
        if is_floor {
            floor.append(&mesh);
        } else {
            walls.append(&mesh);
        }
    }

    // The level never moves and neither do its panels, so the bounce at its
    // vertices is worked out once here, with the shaders' own falloff,
    // rather than by every vertex shader every frame ([533], §6 of
    // apps/gallery.md: on a software rasteriser that loop cost Low a sixth
    // of its frame).
    let lights = level.ceiling_panels();
    for vertex in floor.vertices.iter_mut().chain(&mut walls.vertices) {
        let p = Vec3::from_array(vertex.position);
        vertex.bounce = bounce_strength(&lights, p, Vec3::from_array(vertex.normal));
    }

    let mut panels = Mesh::default();
    for panel in level.ceiling_panes() {
        let c = panel.center;
        let base = panels.vertices.len() as u32;
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            panels.vertices.push(Vertex {
                position: [c.x + dx * panel.half.x, c.y, c.z + dz * panel.half.y],
                normal: [0.0, -1.0, 0.0],
                uv: [(dx + 1.0) / 2.0, (dz + 1.0) / 2.0],
                tangent: [1.0, 0.0, 0.0],
                bitangent: [0.0, 0.0, 1.0],
                bounce: 0.0,
            });
        }
        panels
            .indices
            .extend([0, 1, 2, 2, 1, 3].iter().map(|i| base + i));
    }

    LevelMeshes {
        floor,
        walls,
        panels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri_normal(mesh: &Mesh, tri: usize) -> Vec3 {
        let p =
            |i: usize| Vec3::from_array(mesh.vertices[mesh.indices[tri * 3 + i] as usize].position);
        (p(1) - p(0)).cross(p(2) - p(0)).normalize()
    }

    #[test]
    fn box_matches_three_box_geometry() {
        let m = box_mesh(Vec3::ZERO, Vec3::new(2.0, 4.0, 6.0), &[Vec2::ONE; 6]);
        assert_eq!(m.vertices.len(), 24);
        assert_eq!(m.indices.len(), 36);
        // three: +X face first vertex is (w/2, h/2, d/2) with uv (0, 1).
        assert_eq!(m.vertices[0].position, [1.0, 2.0, 3.0]);
        assert_eq!(m.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(m.vertices[1].position, [1.0, 2.0, -3.0]);
        assert_eq!(m.vertices[1].uv, [1.0, 1.0]);
        assert_eq!(m.vertices[2].position, [1.0, -2.0, 3.0]);
        assert_eq!(m.vertices[2].uv, [0.0, 0.0]);
        // +Z face (index 4): top-left of the picture is (-w/2, h/2, d/2), uv (0, 1).
        let front = &m.vertices[FRONT_FACE * 4..FRONT_FACE * 4 + 4];
        assert_eq!(front[0].position, [-1.0, 2.0, 3.0]);
        assert_eq!(front[0].uv, [0.0, 1.0]);
        assert_eq!(front[3].position, [1.0, -2.0, 3.0]);
        assert_eq!(front[3].uv, [1.0, 0.0]);
        assert_eq!(&m.indices[..6], &[0, 2, 1, 2, 3, 1]);
    }

    #[test]
    fn faces_wind_counter_clockwise_and_frames_are_right_handed() {
        let m = box_mesh(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(2.0, 4.0, 6.0),
            &[Vec2::ONE; 6],
        );
        for tri in 0..12 {
            let v = m.vertices[m.indices[tri * 3] as usize];
            let n = Vec3::from_array(v.normal);
            assert!(
                (tri_normal(&m, tri) - n).length() < 1e-5,
                "triangle {tri} winds inward"
            );
            let t = Vec3::from_array(v.tangent);
            let b = Vec3::from_array(v.bitangent);
            assert!(
                (t.cross(b) - n).length() < 1e-5,
                "frame of triangle {tri} is mirrored"
            );
        }
    }

    #[test]
    fn tangents_follow_the_uvs() {
        let size = Vec3::new(2.0, 4.0, 6.0);
        let m = box_mesh(Vec3::ZERO, size, &tiled_uv_scale(size, 2.0));
        for face in 0..6 {
            let v = &m.vertices[face * 4..face * 4 + 4];
            let p = |i: usize| Vec3::from_array(v[i].position);
            let uv = |i: usize| Vec2::from_array(v[i].uv);
            // Along ix (vertex 0 → 1) only U changes; along iy (0 → 2) only V.
            let du = uv(1) - uv(0);
            let dv = uv(2) - uv(0);
            assert!(du.y == 0.0 && dv.x == 0.0);
            let t = (p(1) - p(0)) / du.x;
            let b = (p(2) - p(0)) / dv.y;
            // One repeat spans 2 m, so dP/dU and dP/dV are 2 m long.
            assert!((t - Vec3::from_array(v[0].tangent) * 2.0).length() < 1e-5);
            assert!((b - Vec3::from_array(v[0].bitangent) * 2.0).length() < 1e-5);
        }
    }

    #[test]
    fn level_batches_hold_every_chunk() {
        let level = Level::compile();
        let meshes = level_meshes(&level);
        // 48 floor slabs; 12 triangles each, whole.
        assert_eq!(meshes.floor.triangle_count(), 48 * 12);
        // The 48 ceiling slabs whole; each of the 35 walls 6 m tall, its
        // four upright faces cut into three rows.
        assert_eq!(
            meshes.walls.triangle_count(),
            48 * 12 + 35 * (4 * 3 * 2 + 2 * 2)
        );
        // Each cell's field drawn as 3 × 3 panes ([535]).
        assert_eq!(meshes.panels.triangle_count(), 48 * 9 * 2);
        // A 4 m floor slab tiles twice across its top face.
        let top = &meshes.floor.vertices[8..12];
        assert_eq!(top[1].uv, [2.0, 2.0]);
    }

    #[test]
    fn wall_rows_are_no_taller_than_the_bounce_step() {
        let meshes = level_meshes(&Level::compile());
        for tri in meshes.walls.indices.chunks(3) {
            let v = |i: u32| meshes.walls.vertices[i as usize];
            if v(tri[0]).normal[1] != 0.0 {
                continue;
            }
            let ys = tri.iter().map(|&i| v(i).position[1]);
            let span = ys.clone().fold(f32::MIN, f32::max) - ys.fold(f32::MAX, f32::min);
            assert!(span <= BOUNCE_STEP + 1e-4, "{span}");
        }
    }

    #[test]
    fn the_level_carries_the_bounce_at_its_vertices() {
        let level = Level::compile();
        let meshes = level_meshes(&level);
        let lights = level.ceiling_panels();
        for v in meshes.floor.vertices.iter().chain(&meshes.walls.vertices) {
            let p = Vec3::from_array(v.position);
            let n = Vec3::from_array(v.normal);
            assert_eq!(v.bounce, bounce_strength(&lights, p, n));
        }
        // Brighter under the ceiling than at the foot of the same wall.
        let wall_at = |y: f32| {
            meshes
                .walls
                .vertices
                .iter()
                .find(|v| {
                    let p = Vec3::from_array(v.position);
                    p.distance(Vec3::new(-15.6, y, -10.0)) < 1e-3 && v.normal == [1.0, 0.0, 0.0]
                })
                .map(|v| v.bounce)
        };
        assert!(
            wall_at(6.0) > wall_at(0.0),
            "{:?} {:?}",
            wall_at(6.0),
            wall_at(0.0)
        );
        assert!(meshes.panels.vertices.iter().all(|v| v.bounce == 0.0));
    }

    #[test]
    fn the_hall_is_drawn_with_its_lantern_panes() {
        let level = Level::of(gallery_core::Space::Hall);
        let meshes = level_meshes(&level);
        assert_eq!(meshes.panels.triangle_count(), 98 * 2);
        // An 8.5 m wall is cut into five rows.
        let mut heights: Vec<f32> = meshes
            .walls
            .vertices
            .iter()
            .filter(|v| {
                let p = Vec3::from_array(v.position);
                (p.x + 19.6).abs() < 1e-4 && (p.z + 8.0).abs() < 2.1 && v.normal == [1.0, 0.0, 0.0]
            })
            .map(|v| v.position[1])
            .collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        assert_eq!(heights.len(), 6, "{heights:?}");
        // The panes hang just under the lantern's roof, far above the walls.
        assert!(meshes.panels.vertices.iter().all(|v| v.position[1] > 10.7));
    }
}
