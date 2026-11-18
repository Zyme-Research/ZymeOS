//! Data-driven level definition, ported from `src/levelData.js`.
//!
//! The gallery is authored as a cell grid ([`LAYOUT_MAP`]) that [`Level::compile`]
//! expands into a flat list of axis-aligned box [`Chunk`]s. That list is the
//! level: the physics world makes one static cuboid per chunk and the renderer
//! makes one box per chunk.

use glam::{Quat, Vec3};

/// Metres per grid cell.
pub const GRID: f32 = 4.0;
/// Interior height: floor top (y = 0) to ceiling.
pub const WALL_HEIGHT: f32 = 6.0;
/// Wall, floor and ceiling slab thickness.
pub const WALL_THICK: f32 = 0.4;
/// Raised-platform height (climbed by stairs).
pub const PLATFORM_H: f32 = 2.0;
/// Steps per ramp cell.
pub const STAIR_STEPS: u32 = 6;

/// Cell legend: `#` void, `.` gallery floor, `S` spawn-room floor, `c` corridor
/// floor, `P` raised platform, `r` ramp. Rows run north (−z) to south (+z),
/// columns west (−x) to east.
pub const LAYOUT_MAP: [&str; 8] = [
    "##########",
    "#........#",
    "#........#",
    "#..SSSS..#",
    "#..SSSS..#",
    "#..SSSS..#",
    "#........#",
    "##########",
];

/// A freestanding interior wall: centre and footprint in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Partition {
    pub cx: f32,
    pub cz: f32,
    pub sx: f32,
    pub sz: f32,
}

/// The interior partition walls ("the floorplan").
pub const PARTITIONS: [Partition; 7] = [
    Partition {
        cx: -8.0,
        cz: -12.5,
        sx: WALL_THICK,
        sz: 3.0,
    },
    Partition {
        cx: -8.0,
        cz: -6.0,
        sx: WALL_THICK,
        sz: 6.0,
    },
    Partition {
        cx: -8.0,
        cz: 0.5,
        sx: WALL_THICK,
        sz: 3.0,
    },
    Partition {
        cx: -12.0,
        cz: -6.0,
        sx: 8.0,
        sz: WALL_THICK,
    },
    Partition {
        cx: -12.0,
        cz: 2.0,
        sx: 8.0,
        sz: WALL_THICK,
    },
    Partition {
        cx: 2.0,
        cz: -8.0,
        sx: 6.0,
        sz: WALL_THICK,
    },
    Partition {
        cx: 10.0,
        cz: 2.0,
        sx: WALL_THICK,
        sz: 6.0,
    },
];

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// What a chunk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkKind {
    Floor,
    Ceiling,
    Wall,
    Platform,
    Step,
}

impl ChunkKind {
    /// Floors, platforms and steps take the floor material and are walked on.
    pub fn is_walkable_surface(self) -> bool {
        matches!(self, Self::Floor | Self::Platform | Self::Step)
    }
}

/// Texture tag of a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Spawn,
    Gallery,
    Corridor,
    Platform,
    Ramp,
    Ceiling,
}

/// One axis-aligned box of level geometry, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chunk {
    pub kind: ChunkKind,
    pub area: Area,
    pub center: Vec3,
    pub size: Vec3,
}

/// A walkable grid cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub col: i32,
    pub row: i32,
    pub ch: u8,
    pub area: Area,
    pub elev: f32,
}

/// Spawn-room interior bounds (what the piles scatter within).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub wall_thickness: f32,
}

/// A pose a picture can be hung at: flush on a wall, front facing the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HangPose {
    pub position: Vec3,
    pub rotation: Quat,
}

fn cell_at(col: i32, row: i32) -> u8 {
    let (Ok(c), Ok(r)) = (usize::try_from(col), usize::try_from(row)) else {
        return b'#';
    };
    LAYOUT_MAP
        .get(r)
        .and_then(|line| line.as_bytes().get(c))
        .copied()
        .unwrap_or(b'#')
}

fn is_walkable(ch: u8) -> bool {
    matches!(ch, b'S' | b'.' | b'c' | b'P' | b'r')
}

fn area_of(ch: u8) -> Area {
    match ch {
        b'S' => Area::Spawn,
        b'c' => Area::Corridor,
        b'P' => Area::Platform,
        b'r' => Area::Ramp,
        _ => Area::Gallery,
    }
}

fn elev_of(ch: u8) -> f32 {
    if ch == b'P' { PLATFORM_H } else { 0.0 }
}

/// The compiled level.
#[derive(Debug, Clone)]
pub struct Level {
    chunks: Vec<Chunk>,
    cells: Vec<Cell>,
    room: Room,
    center_col: f32,
    center_row: f32,
}

impl Default for Level {
    fn default() -> Self {
        Self::compile()
    }
}

impl Level {
    /// Compile the cell grid into box chunks. Deterministic and pure.
    pub fn compile() -> Self {
        let (mut min_c, mut max_c, mut min_r, mut max_r) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        let rows = LAYOUT_MAP.len() as i32;
        let cols = LAYOUT_MAP.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
        for r in 0..rows {
            for c in 0..cols {
                if cell_at(c, r) == b'S' {
                    min_c = min_c.min(c);
                    max_c = max_c.max(c);
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                }
            }
        }
        let center_col = (min_c + max_c) as f32 / 2.0;
        let center_row = (min_r + max_r) as f32 / 2.0;
        let room = Room {
            width: (max_c - min_c + 1) as f32 * GRID,
            depth: (max_r - min_r + 1) as f32 * GRID,
            height: WALL_HEIGHT,
            wall_thickness: WALL_THICK,
        };

        let mut level = Self {
            chunks: Vec::new(),
            cells: Vec::new(),
            room,
            center_col,
            center_row,
        };

        for r in 0..rows {
            for c in 0..cols {
                let ch = cell_at(c, r);
                if !is_walkable(ch) {
                    continue;
                }
                let area = area_of(ch);
                let elev = elev_of(ch);
                level.cells.push(Cell {
                    col: c,
                    row: r,
                    ch,
                    area,
                    elev,
                });
                let (cx, cz) = level.cell_to_world(c, r);

                // Walkable surface.
                match ch {
                    b'P' => level.chunks.push(Chunk {
                        kind: ChunkKind::Platform,
                        area,
                        center: Vec3::new(cx, PLATFORM_H / 2.0, cz),
                        size: Vec3::new(GRID, PLATFORM_H, GRID),
                    }),
                    b'r' => {
                        let hi = DIRS
                            .iter()
                            .copied()
                            .find(|(dc, dr)| cell_at(c + dc, r + dr) == b'P')
                            .unwrap_or((0, -1));
                        push_stairs(&mut level.chunks, area, cx, cz, hi);
                    }
                    _ => level.chunks.push(Chunk {
                        kind: ChunkKind::Floor,
                        area,
                        center: Vec3::new(cx, -WALL_THICK / 2.0, cz),
                        size: Vec3::new(GRID, WALL_THICK, GRID),
                    }),
                }

                // Ceiling over every walkable cell.
                level.chunks.push(Chunk {
                    kind: ChunkKind::Ceiling,
                    area: Area::Ceiling,
                    center: Vec3::new(cx, WALL_HEIGHT + WALL_THICK / 2.0, cz),
                    size: Vec3::new(GRID, WALL_THICK, GRID),
                });

                // A wall on every edge that faces a void or off-map cell.
                for (dc, dr) in DIRS {
                    if is_walkable(cell_at(c + dc, r + dr)) {
                        continue;
                    }
                    let h = WALL_HEIGHT - elev;
                    let off = GRID / 2.0 - WALL_THICK / 2.0;
                    level.chunks.push(Chunk {
                        kind: ChunkKind::Wall,
                        area,
                        center: Vec3::new(
                            cx + dc as f32 * off,
                            elev + h / 2.0,
                            cz + dr as f32 * off,
                        ),
                        size: Vec3::new(
                            if dc != 0 { WALL_THICK } else { GRID },
                            h,
                            if dr != 0 { WALL_THICK } else { GRID },
                        ),
                    });
                }
            }
        }

        for p in PARTITIONS {
            level.chunks.push(Chunk {
                kind: ChunkKind::Wall,
                area: Area::Gallery,
                center: Vec3::new(p.cx, WALL_HEIGHT / 2.0, p.cz),
                size: Vec3::new(p.sx, WALL_HEIGHT, p.sz),
            });
        }

        level
    }

    /// Every box of level geometry.
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// Every walkable cell, row by row.
    pub fn walkable_cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Spawn-room interior bounds, centred on the origin.
    pub fn room(&self) -> Room {
        self.room
    }

    /// World-space centre `(x, z)` of a grid cell.
    pub fn cell_to_world(&self, col: i32, row: i32) -> (f32, f32) {
        (
            (col as f32 - self.center_col) * GRID,
            (row as f32 - self.center_row) * GRID,
        )
    }

    /// The grid cell the connectivity search starts from.
    pub fn spawn_cell(&self) -> (i32, i32) {
        // JS Math.round rounds half up.
        (
            (self.center_col + 0.5).floor() as i32,
            (self.center_row + 0.5).floor() as i32,
        )
    }

    /// The character at a grid cell (`#` outside the map).
    pub fn cell_at(&self, col: i32, row: i32) -> u8 {
        cell_at(col, row)
    }

    /// True if the cell character is walkable.
    pub fn is_walkable(ch: u8) -> bool {
        is_walkable(ch)
    }

    /// Evenly spaced hanging poses along every wall face that looks onto
    /// floor (perimeter walls and both faces of each partition), `spacing`
    /// metres apart, each `standoff` metres off the wall surface, one row per
    /// entry of `heights` (centre height in metres). Deterministic order: row
    /// by row, walls in chunk order. A host that hangs pictures itself
    /// (view-only mode) can take the first `n`.
    pub fn hang_slots(&self, spacing: f32, heights: &[f32], standoff: f32) -> Vec<HangPose> {
        let mut slots = Vec::new();
        for &height in heights {
            for chunk in self.chunks.iter().filter(|c| c.kind == ChunkKind::Wall) {
                let along_x = chunk.size.x > chunk.size.z;
                let length = if along_x { chunk.size.x } else { chunk.size.z };
                let half_thick = if along_x { chunk.size.z } else { chunk.size.x } / 2.0;
                // Short stubs (door jambs) hold nothing.
                if length < spacing {
                    continue;
                }
                let count = (length / spacing).floor() as u32;
                for side in [1.0_f32, -1.0] {
                    let normal = if along_x {
                        Vec3::new(0.0, 0.0, side)
                    } else {
                        Vec3::new(side, 0.0, 0.0)
                    };
                    // Only faces that look onto walkable floor are usable.
                    let probe = chunk.center + normal * (half_thick + 0.5);
                    if !self.is_floor_at(probe.x, probe.z) {
                        continue;
                    }
                    for i in 0..count {
                        let t = (i as f32 + 0.5) / count as f32 - 0.5;
                        let along = if along_x {
                            Vec3::new(t * length, 0.0, 0.0)
                        } else {
                            Vec3::new(0.0, 0.0, t * length)
                        };
                        slots.push(HangPose {
                            position: Vec3::new(chunk.center.x, height, chunk.center.z)
                                + along
                                + normal * (half_thick + standoff),
                            rotation: facing_rotation(normal),
                        });
                    }
                }
            }
        }
        slots
    }

    fn is_floor_at(&self, x: f32, z: f32) -> bool {
        let col = (x / GRID + self.center_col + 0.5).floor() as i32;
        let row = (z / GRID + self.center_row + 0.5).floor() as i32;
        is_walkable(cell_at(col, row))
    }
}

/// The rotation that points a canvas's front (+Z) along `normal`, upright.
/// Same basis as the wall-hanging pose in `grab.js`.
pub fn facing_rotation(normal: Vec3) -> Quat {
    let n = normal.normalize();
    let x_axis = Vec3::Y.cross(n).normalize();
    let y_axis = n.cross(x_axis).normalize();
    Quat::from_mat3(&glam::Mat3::from_cols(x_axis, y_axis, n))
}

fn push_stairs(chunks: &mut Vec<Chunk>, area: Area, cx: f32, cz: f32, hi: (i32, i32)) {
    let (dc, dr) = (hi.0 as f32, hi.1 as f32);
    let tread = GRID / STAIR_STEPS as f32;
    let step_h = PLATFORM_H / STAIR_STEPS as f32;
    for i in 0..STAIR_STEPS {
        let top_y = (i + 1) as f32 * step_h;
        let along = -(GRID / 2.0) + (i as f32 + 0.5) * tread;
        chunks.push(Chunk {
            kind: ChunkKind::Step,
            area,
            center: Vec3::new(cx + dc * along, top_y / 2.0, cz + dr * along),
            size: Vec3::new(
                if hi.0 != 0 { tread } else { GRID },
                top_y,
                if hi.1 != 0 { tread } else { GRID },
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    #[test]
    fn room_is_the_spawn_block_centred_on_the_origin() {
        let level = Level::compile();
        let room = level.room();
        assert_eq!(room.width, 16.0);
        assert_eq!(room.depth, 12.0);
        assert_eq!(room.height, 6.0);
        assert_eq!(room.wall_thickness, 0.4);
        // Spawn block columns 3..=6, rows 3..=5.
        assert_eq!(level.cell_to_world(3, 3), (-6.0, -4.0));
        assert_eq!(level.cell_to_world(6, 5), (6.0, 4.0));
        assert_eq!(level.spawn_cell(), (5, 4));
    }

    #[test]
    fn chunk_counts_match_the_javascript() {
        // node -e "import('./src/levelData.js').then(m => ...)" gives:
        // 48 floor, 48 ceiling, 28 perimeter walls + 7 partitions, 131 total.
        let level = Level::compile();
        let count = |k: ChunkKind| level.chunks().iter().filter(|c| c.kind == k).count();
        assert_eq!(level.walkable_cells().len(), 48);
        assert_eq!(count(ChunkKind::Floor), 48);
        assert_eq!(count(ChunkKind::Ceiling), 48);
        assert_eq!(count(ChunkKind::Wall), 28 + 7);
        assert_eq!(level.chunks().len(), 131);
    }

    #[test]
    fn first_chunks_match_the_javascript() {
        let level = Level::compile();
        let c = level.chunks();
        // Cell (1,1): floor, ceiling, then walls on its -x and -z edges.
        assert_eq!(c[0].kind, ChunkKind::Floor);
        assert_eq!(c[0].center, Vec3::new(-14.0, -0.2, -12.0));
        assert_eq!(c[0].size, Vec3::new(4.0, 0.4, 4.0));
        assert_eq!(c[1].kind, ChunkKind::Ceiling);
        assert_eq!(c[1].center, Vec3::new(-14.0, 6.2, -12.0));
        assert_eq!(c[2].kind, ChunkKind::Wall);
        assert_eq!(c[2].center, Vec3::new(-15.8, 3.0, -12.0));
        assert_eq!(c[2].size, Vec3::new(0.4, 6.0, 4.0));
        assert_eq!(c[3].center, Vec3::new(-14.0, 3.0, -13.8));
        assert_eq!(c[3].size, Vec3::new(4.0, 6.0, 0.4));
        // Last chunk is the last partition.
        let last = c[c.len() - 1];
        assert_eq!(last.center, Vec3::new(10.0, 3.0, 2.0));
        assert_eq!(last.size, Vec3::new(0.4, 6.0, 6.0));
    }

    // --- Port of scripts/validate-level.js ---------------------------------

    #[test]
    fn walls_have_usable_height() {
        let level = Level::compile();
        for c in level.chunks().iter().filter(|c| c.kind == ChunkKind::Wall) {
            assert!(
                c.size.y > 0.5,
                "wall at {:?} has no usable height",
                c.center
            );
        }
    }

    #[test]
    fn walkable_surfaces_do_not_overlap_or_float() {
        let level = Level::compile();
        let surfaces: Vec<&Chunk> = level
            .chunks()
            .iter()
            .filter(|c| c.kind.is_walkable_surface())
            .collect();
        for (i, a) in surfaces.iter().enumerate() {
            assert!(
                a.center.y - a.size.y / 2.0 <= 0.05,
                "floating surface at {:?}",
                a.center
            );
            for b in &surfaces[i + 1..] {
                let d = (a.center - b.center).abs();
                let h = (a.size + b.size) / 2.0 - Vec3::splat(1e-6);
                assert!(
                    !(d.x < h.x && d.z < h.z && d.y < h.y),
                    "overlapping surfaces at {:?} and {:?}",
                    a.center,
                    b.center
                );
            }
        }
    }

    #[test]
    fn every_walkable_cell_is_reachable_from_spawn() {
        let level = Level::compile();
        let cells = level.walkable_cells();
        let find = |c: i32, r: i32| cells.iter().find(|k| k.col == c && k.row == r);
        let (sc, sr) = level.spawn_cell();
        let start = find(sc, sr).expect("spawn cell is walkable");
        let mut seen = HashSet::from([(start.col, start.row)]);
        let mut queue = VecDeque::from([*start]);
        while let Some(cur) = queue.pop_front() {
            for (dc, dr) in DIRS {
                let Some(nb) = find(cur.col + dc, cur.row + dr) else {
                    continue;
                };
                let connected = cur.elev == nb.elev || cur.ch == b'r' || nb.ch == b'r';
                if connected && seen.insert((nb.col, nb.row)) {
                    queue.push_back(*nb);
                }
            }
        }
        assert_eq!(seen.len(), cells.len());
    }

    #[test]
    fn every_void_facing_edge_has_a_wall() {
        let level = Level::compile();
        let mut void_edges = 0;
        for c in level.walkable_cells() {
            for (dc, dr) in DIRS {
                if !is_walkable(cell_at(c.col + dc, c.row + dr)) {
                    void_edges += 1;
                }
            }
        }
        assert_eq!(void_edges, 28);
    }

    #[test]
    fn facing_rotation_points_front_along_the_normal_and_stays_upright() {
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let q = facing_rotation(n);
            assert!((q * Vec3::Z - n).length() < 1e-5);
            assert!((q * Vec3::Y - Vec3::Y).length() < 1e-5);
        }
    }

    #[test]
    fn hang_slots_sit_inside_the_building_facing_floor() {
        let level = Level::compile();
        let slots = level.hang_slots(2.0, &[1.6], 0.045);
        assert!(slots.len() >= 60, "only {} slots", slots.len());
        assert_eq!(
            level.hang_slots(2.0, &[1.6, 3.0], 0.045).len(),
            slots.len() * 2
        );
        for s in &slots {
            assert!(s.position.x.abs() < 16.0 && s.position.z > -14.0 && s.position.z < 10.0);
            let front = s.rotation * Vec3::Z;
            let ahead = s.position + front * 0.5;
            assert!(level.is_floor_at(ahead.x, ahead.z));
            assert!((s.position.y - 1.6).abs() < 1e-6);
        }
    }
}
