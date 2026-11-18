//! Mesh building: a port of three.js r169 `BoxGeometry` and of the batching
//! in `src/level.js` and `src/lighting.js`.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use gallery_core::level::{ChunkKind, GRID, Level, WALL_HEIGHT};

/// Metres of world covered by one texture repeat on floors.
pub const FLOOR_TILE: f32 = 2.0;
/// Metres of world covered by one texture repeat on walls and the ceiling.
pub const WALL_TILE: f32 = 4.0;
/// Total margin per axis between a ceiling panel and its 4 m cell.
pub const PANEL_INSET: f32 = 0.7;
/// How far a panel hangs below the ceiling slab's bottom face.
pub const PANEL_DROP: f32 = 0.03;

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
    let mut mesh = Mesh::default();
    for (face, scale) in FACES.iter().zip(uv_scale) {
        push_face(&mut mesh, face, center, size, *scale);
    }
    mesh
}

fn push_face(mesh: &mut Mesh, face: &Face, center: Vec3, size: Vec3, uv_scale: Vec2) {
    let dims = size.to_array();
    let (width, height, depth) = (dims[face.u], dims[face.v], dims[face.w]);
    let base = mesh.vertices.len() as u32;
    let mut normal = [0.0; 3];
    normal[face.w] = face.wsign;
    // U grows with ix, V shrinks with iy (uv.y = 1 - iy).
    let mut tangent = [0.0; 3];
    tangent[face.u] = face.udir;
    let mut bitangent = [0.0; 3];
    bitangent[face.v] = -face.vdir;
    for iy in 0..2 {
        let y = iy as f32 * height - height / 2.0;
        for ix in 0..2 {
            let x = ix as f32 * width - width / 2.0;
            let mut p = [0.0; 3];
            p[face.u] = x * face.udir;
            p[face.v] = y * face.vdir;
            p[face.w] = depth / 2.0 * face.wsign;
            mesh.vertices.push(Vertex {
                position: (Vec3::from_array(p) + center).to_array(),
                normal,
                uv: [ix as f32 * uv_scale.x, (1 - iy) as f32 * uv_scale.y],
                tangent,
                bitangent,
            });
        }
    }
    // a = 0, b = 2, c = 3, d = 1: (a, b, d), (b, c, d).
    mesh.indices
        .extend([0, 2, 1, 2, 3, 1].iter().map(|i| base + i));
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
/// ceiling panels, one per walkable cell.
pub fn level_meshes(level: &Level) -> LevelMeshes {
    let mut floor = Mesh::default();
    let mut walls = Mesh::default();
    for chunk in level.chunks() {
        let is_floor = matches!(
            chunk.kind,
            ChunkKind::Floor | ChunkKind::Platform | ChunkKind::Step
        );
        let tile = if is_floor { FLOOR_TILE } else { WALL_TILE };
        let mesh = box_mesh(chunk.center, chunk.size, &tiled_uv_scale(chunk.size, tile));
        if is_floor {
            floor.append(&mesh);
        } else {
            walls.append(&mesh);
        }
    }

    let mut panels = Mesh::default();
    let half = (GRID - PANEL_INSET) / 2.0;
    let y = WALL_HEIGHT - PANEL_DROP;
    for cell in level.walkable_cells() {
        let (x, z) = level.cell_to_world(cell.col, cell.row);
        let base = panels.vertices.len() as u32;
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            panels.vertices.push(Vertex {
                position: [x + dx * half, y, z + dz * half],
                normal: [0.0, -1.0, 0.0],
                uv: [(dx + 1.0) / 2.0, (dz + 1.0) / 2.0],
                tangent: [1.0, 0.0, 0.0],
                bitangent: [0.0, 0.0, 1.0],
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
        // 48 floor slabs; 48 ceiling slabs + 35 walls; 12 triangles each.
        assert_eq!(meshes.floor.triangle_count(), 48 * 12);
        assert_eq!(meshes.walls.triangle_count(), (48 + 35) * 12);
        assert_eq!(meshes.panels.triangle_count(), 48 * 2);
        // A 4 m floor slab tiles twice across its top face.
        let top = &meshes.floor.vertices[8..12];
        assert_eq!(top[1].uv, [2.0, 2.0]);
    }
}
