//! Data-driven level definition, ported from `src/levelData.js`.
//!
//! Gallery has two [`Space`]s ([532]): the room the port began with and the
//! skylit hall. Each is authored as a cell grid ([`LAYOUT_MAP`],
//! [`HALL_MAP`]) plus freestanding walls, which [`Level::of`] expands into a
//! flat list of axis-aligned box [`Chunk`]s. That list is the level: the
//! physics world makes one static cuboid per chunk and the renderer makes one
//! box per chunk.

use glam::{Quat, Vec2, Vec3};

/// Metres per grid cell.
pub const GRID: f32 = 4.0;
/// The room's interior height: floor top (y = 0) to ceiling. Each space has
/// its own ([`Level::wall_height`]).
pub const WALL_HEIGHT: f32 = 6.0;
/// The skylit hall's interior height, outside its lantern.
pub const HALL_HEIGHT: f32 = 8.5;
/// Wall, floor and ceiling slab thickness.
pub const WALL_THICK: f32 = 0.4;
/// Raised-platform height (climbed by stairs).
pub const PLATFORM_H: f32 = 2.0;
/// Steps per ramp cell.
pub const STAIR_STEPS: u32 = 6;
/// Total margin per axis between a ceiling panel and its 4 m cell.
pub const PANEL_INSET: f32 = 0.7;
/// How far a panel hangs below the ceiling slab's bottom face.
pub const PANEL_DROP: f32 = 0.03;
/// The room's glazed field per 4 m cell, as drawn: the beams between cells
/// are a wall's thickness, so they run over the walls' lines ([535]).
pub const ROOM_FIELD: f32 = GRID - WALL_THICK;
/// Panes per side of a room cell's field: 3 × 3, about 1.1 m each, near the
/// hall's lantern panes ([535]).
pub const ROOM_PANES: u32 = 3;
/// The mullions' width between a room cell's panes.
pub const ROOM_MULLION: f32 = 0.1;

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

/// A freestanding box standing on the floor: centre and footprint in
/// metres, and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Partition {
    pub cx: f32,
    pub cz: f32,
    pub sx: f32,
    pub sz: f32,
    pub sy: f32,
}

/// The interior partition walls ("the floorplan").
pub const PARTITIONS: [Partition; 7] = [
    Partition {
        cx: -8.0,
        cz: -12.5,
        sx: WALL_THICK,
        sz: 3.0,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: -8.0,
        cz: -6.0,
        sx: WALL_THICK,
        sz: 6.0,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: -8.0,
        cz: 0.5,
        sx: WALL_THICK,
        sz: 3.0,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: -12.0,
        cz: -6.0,
        sx: 8.0,
        sz: WALL_THICK,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: -12.0,
        cz: 2.0,
        sx: 8.0,
        sz: WALL_THICK,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: 2.0,
        cz: -8.0,
        sx: 6.0,
        sz: WALL_THICK,
        sy: WALL_HEIGHT,
    },
    Partition {
        cx: 10.0,
        cz: 2.0,
        sx: WALL_THICK,
        sz: 6.0,
        sy: WALL_HEIGHT,
    },
];

/// The skylit hall ([532]), measured from the author's `gallery24.blend`: one
/// hall 40 × 20 m on the grid (10 × 5 cells), the long axis east–west. The
/// `S` block is where new pictures pile up, and sets the origin: the hall's
/// middle.
pub const HALL_MAP: [&str; 7] = [
    "############",
    "#..........#",
    "#.SSSSSSSS.#",
    "#.SSSSSSSS.#",
    "#.SSSSSSSS.#",
    "#..........#",
    "############",
];

/// The hall's height inside the lantern's two bays.
pub const LANTERN_HEIGHT: f32 = 10.8;
/// The divider's height: it doesn't reach the ceiling.
pub const DIVIDER_HEIGHT: f32 = 5.6;

/// The hall's divider: a freestanding T whose 17 m bar runs east–west 3 m
/// south of the centre line and whose stem runs 6 m north from the bar's
/// middle. Both faces of both arms hang pictures; piles keep clear of it.
pub const HALL_DIVIDER: [Partition; 2] = [
    Partition {
        cx: -3.5,
        cz: 3.0,
        sx: 17.0,
        sz: WALL_THICK,
        sy: DIVIDER_HEIGHT,
    },
    Partition {
        cx: -3.5,
        cz: -0.1,
        sx: WALL_THICK,
        sz: 5.8,
        sy: DIVIDER_HEIGHT,
    },
];

/// The east wall's outer thirds, standing 0.5 m proud so that its middle
/// third steps out.
pub const HALL_PARTITIONS: [Partition; 2] = [
    Partition {
        cx: 19.35,
        cz: -6.4,
        sx: 0.5,
        sz: 6.4,
        sy: HALL_HEIGHT,
    },
    Partition {
        cx: 19.35,
        cz: 6.4,
        sx: 0.5,
        sz: 6.4,
        sy: HALL_HEIGHT,
    },
];

/// A pilaster on a long wall of the hall: 0.5 m wide, 0.3 m proud.
const fn pilaster(cx: f32, cz: f32) -> Partition {
    Partition {
        cx,
        cz,
        sx: 0.5,
        sz: 0.3,
        sy: HALL_HEIGHT,
    }
}

/// The hall's trim, which holds no pictures: the long walls' pilasters, four
/// a side 8 m apart (the bays), and the closed door in the middle of the west
/// wall.
pub const HALL_TRIM: [Partition; 9] = [
    pilaster(-12.0, -9.45),
    pilaster(-4.0, -9.45),
    pilaster(4.0, -9.45),
    pilaster(12.0, -9.45),
    pilaster(-12.0, 9.45),
    pilaster(-4.0, 9.45),
    pilaster(4.0, 9.45),
    pilaster(12.0, 9.45),
    Partition {
        cx: -19.54,
        cz: 0.0,
        sx: 0.12,
        sz: 1.8,
        sy: 2.4,
    },
];

/// A skylight lantern: a well in the ceiling, split into bays side by side
/// along x by a beam, its roof glazed with a grid of panes. The panes are
/// the space's ceiling panels, its light ([533]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lantern {
    pub cx: f32,
    pub cz: f32,
    /// The well's opening along x and z.
    pub sx: f32,
    pub sz: f32,
    /// The ceiling inside it.
    pub height: f32,
    pub bays: u32,
    /// The beam between bays, along x.
    pub beam: f32,
    /// Panes per bay along x and z.
    pub panes: (u32, u32),
    /// The mullions' width: the gap between panes.
    pub mullion: f32,
}

/// The hall's lantern: about 22 × 10.5 m in two bays, panes about 1.5 m.
pub const HALL_LANTERN: Lantern = Lantern {
    cx: 0.0,
    cz: 0.0,
    sx: 22.0,
    sz: 10.5,
    height: LANTERN_HEIGHT,
    bays: 2,
    beam: 0.6,
    panes: (7, 7),
    mullion: 0.12,
};

/// One of Gallery's spaces. Each keeps its own hanging ([532]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Space {
    /// The room the port began with: 32 × 24 m, 6 m high, panels over every
    /// cell.
    #[default]
    Room,
    /// The skylit hall: 40 × 20 m, 8.5 m high, lit by its lantern.
    Hall,
}

impl Space {
    /// Every space, in the order Space ▸ lists them.
    pub const ALL: [Space; 2] = [Space::Room, Space::Hall];

    /// Its name in the saved state.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Room => "room",
            Self::Hall => "hall",
        }
    }

    /// Its name in the menu.
    pub fn name(self) -> &'static str {
        match self {
            Self::Room => "Room",
            Self::Hall => "Skylit hall",
        }
    }

    /// The space a slug names.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|space| space.slug() == slug)
    }

    /// Its place in [`Space::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    fn plan(self) -> &'static Plan {
        match self {
            Self::Room => &ROOM_PLAN,
            Self::Hall => &HALL_PLAN,
        }
    }
}

/// What a space is drawn from.
struct Plan {
    map: &'static [&'static str],
    partitions: &'static [Partition],
    /// Freestanding walls in the pile area, which piles keep clear of.
    divider: &'static [Partition],
    trim: &'static [Partition],
    wall_height: f32,
    lantern: Option<Lantern>,
    /// Where the player starts, `(x, z)`, and the way they face (yaw).
    spawn: (f32, f32),
    yaw: f32,
}

static ROOM_PLAN: Plan = Plan {
    map: &LAYOUT_MAP,
    partitions: &PARTITIONS,
    divider: &[],
    trim: &[],
    wall_height: WALL_HEIGHT,
    lantern: None,
    spawn: (0.0, 8.0),
    yaw: 0.0,
};

/// The hall: the player starts by the west door looking east, down the hall,
/// so the lantern and the divider read on the first frame.
static HALL_PLAN: Plan = Plan {
    map: &HALL_MAP,
    partitions: &HALL_PARTITIONS,
    divider: &HALL_DIVIDER,
    trim: &HALL_TRIM,
    wall_height: HALL_HEIGHT,
    lantern: Some(HALL_LANTERN),
    spawn: (-17.5, 0.0),
    yaw: -std::f32::consts::FRAC_PI_2,
};

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// What a chunk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkKind {
    Floor,
    Ceiling,
    Wall,
    Platform,
    Step,
    /// Pilasters, a door: drawn like walls and solid, but nothing hangs on
    /// them.
    Trim,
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

/// A ceiling light: a downward-facing emissive rectangle. The renderer draws
/// it and lets the room brighten towards it (the fake bounce, [533]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CeilingPanel {
    /// Centre of the glowing face, in metres.
    pub center: Vec3,
    /// Half its footprint along x and z.
    pub half: Vec2,
}

/// Spawn-room interior bounds (what the piles scatter within), centred on
/// the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub wall_thickness: f32,
    /// Where the player starts, `(x, z)`: piles keep clear of it.
    pub spawn: (f32, f32),
    /// Freestanding walls inside the bounds that piles keep clear of.
    pub keep_out: &'static [Partition],
}

/// A pose a picture can be hung at: flush on a wall, front facing the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HangPose {
    pub position: Vec3,
    pub rotation: Quat,
}

fn cell_at(map: &[&str], col: i32, row: i32) -> u8 {
    let (Ok(c), Ok(r)) = (usize::try_from(col), usize::try_from(row)) else {
        return b'#';
    };
    map.get(r)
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

/// An axis-aligned rectangle on the floor plan: `(x0, z0, x1, z1)`.
type Rect = (f32, f32, f32, f32);

/// `cell` with `hole` cut out of it: itself if they don't overlap, else up
/// to four strips around the hole.
fn cut(cell: Rect, hole: Rect) -> Vec<Rect> {
    let (x0, z0, x1, z1) = cell;
    let (hx0, hz0, hx1, hz1) = hole;
    if hx0 >= x1 || hx1 <= x0 || hz0 >= z1 || hz1 <= z0 {
        return vec![cell];
    }
    let (mz0, mz1) = (z0.max(hz0), z1.min(hz1));
    [
        (x0, z0, x1, mz0),
        (x0, mz1, x1, z1),
        (x0, mz0, x0.max(hx0), mz1),
        (x1.min(hx1), mz0, x1, mz1),
    ]
    .into_iter()
    .filter(|&(a, b, c, d)| c - a > 1e-4 && d - b > 1e-4)
    .collect()
}

/// The compiled level.
#[derive(Debug, Clone)]
pub struct Level {
    space: Space,
    chunks: Vec<Chunk>,
    cells: Vec<Cell>,
    panels: Vec<CeilingPanel>,
    /// The glowing rectangles as drawn: the room's cells split into panes;
    /// in the hall the panels themselves.
    panes: Vec<CeilingPanel>,
    /// Where the freestanding chunks (partitions, trim, a lantern) start.
    freestanding: usize,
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
    /// The room ([`Space::Room`]).
    pub fn compile() -> Self {
        Self::of(Space::Room)
    }

    /// Compile a space's cell grid into box chunks. Deterministic and pure.
    pub fn of(space: Space) -> Self {
        let plan = space.plan();
        let map = plan.map;
        let wall_height = plan.wall_height;
        let (mut min_c, mut max_c, mut min_r, mut max_r) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        let rows = map.len() as i32;
        let cols = map.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
        for r in 0..rows {
            for c in 0..cols {
                if cell_at(map, c, r) == b'S' {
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
            height: wall_height,
            wall_thickness: WALL_THICK,
            spawn: plan.spawn,
            keep_out: plan.divider,
        };

        let mut level = Self {
            space,
            chunks: Vec::new(),
            cells: Vec::new(),
            panels: Vec::new(),
            panes: Vec::new(),
            freestanding: 0,
            room,
            center_col,
            center_row,
        };
        let hole = plan.lantern.map(|l| {
            (
                l.cx - l.sx / 2.0,
                l.cz - l.sz / 2.0,
                l.cx + l.sx / 2.0,
                l.cz + l.sz / 2.0,
            )
        });

        for r in 0..rows {
            for c in 0..cols {
                let ch = cell_at(map, c, r);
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
                            .find(|(dc, dr)| cell_at(map, c + dc, r + dr) == b'P')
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

                // Ceiling over every walkable cell, less any lantern's well.
                let half = GRID / 2.0;
                let whole = (cx - half, cz - half, cx + half, cz + half);
                let pieces = hole.map_or_else(|| vec![whole], |hole| cut(whole, hole));
                for (x0, z0, x1, z1) in pieces {
                    level.chunks.push(Chunk {
                        kind: ChunkKind::Ceiling,
                        area: Area::Ceiling,
                        center: Vec3::new(
                            (x0 + x1) / 2.0,
                            wall_height + WALL_THICK / 2.0,
                            (z0 + z1) / 2.0,
                        ),
                        size: Vec3::new(x1 - x0, WALL_THICK, z1 - z0),
                    });
                }

                // A wall on every edge that faces a void or off-map cell.
                for (dc, dr) in DIRS {
                    if is_walkable(cell_at(map, c + dc, r + dr)) {
                        continue;
                    }
                    let h = wall_height - elev;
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

        level.freestanding = level.chunks.len();
        for (kind, list) in [
            (ChunkKind::Wall, plan.partitions),
            (ChunkKind::Wall, plan.divider),
            (ChunkKind::Trim, plan.trim),
        ] {
            for p in list {
                level.chunks.push(Chunk {
                    kind,
                    area: Area::Gallery,
                    center: Vec3::new(p.cx, p.sy / 2.0, p.cz),
                    size: Vec3::new(p.sx, p.sy, p.sz),
                });
            }
        }

        (level.panels, level.panes) = match plan.lantern {
            Some(lantern) => {
                push_lantern(&mut level.chunks, lantern, wall_height);
                let panes = lantern_panes(lantern);
                (panes.clone(), panes)
            }
            None => {
                let half = (GRID - PANEL_INSET) / 2.0;
                let y = wall_height - PANEL_DROP;
                let centres: Vec<Vec3> = level
                    .cells
                    .iter()
                    .map(|cell| {
                        let (x, z) = level.cell_to_world(cell.col, cell.row);
                        Vec3::new(x, y, z)
                    })
                    .collect();
                let panels = centres
                    .iter()
                    .map(|&center| CeilingPanel {
                        center,
                        half: Vec2::splat(half),
                    })
                    .collect();
                let panes = centres.into_iter().flat_map(cell_panes).collect();
                (panels, panes)
            }
        };
        level
    }

    /// Which space this is.
    pub fn space(&self) -> Space {
        self.space
    }

    /// Floor top to ceiling, outside any lantern.
    pub fn wall_height(&self) -> f32 {
        self.space.plan().wall_height
    }

    /// Where the player starts: the eye's `(x, z)` and the yaw it faces.
    pub fn spawn(&self) -> ((f32, f32), f32) {
        let plan = self.space.plan();
        (plan.spawn, plan.yaw)
    }

    /// Every box of level geometry.
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// The chunks that stand inside the space rather than round its cells
    /// (partitions, the divider, trim, a lantern's well): the last ones of
    /// [`Level::chunks`], from this index on. A renderer draws them first,
    /// as they hide more than they are hidden.
    pub fn freestanding_from(&self) -> usize {
        self.freestanding
    }

    /// Every walkable cell, row by row.
    pub fn walkable_cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The ceiling panels: in the room one over every walkable cell, in cell
    /// order; in the hall the lantern's panes, bay by bay.
    pub fn ceiling_panels(&self) -> Vec<CeilingPanel> {
        self.panels.clone()
    }

    /// The ceiling's glowing panes as drawn: in the room each cell's field
    /// split [`ROOM_PANES`] × [`ROOM_PANES`] (the light still comes from
    /// [`Self::ceiling_panels`], one per cell); in the hall the lantern's
    /// panes, which are its panels.
    pub fn ceiling_panes(&self) -> &[CeilingPanel] {
        &self.panes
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
        cell_at(self.space.plan().map, col, row)
    }

    /// True if the cell character is walkable.
    pub fn is_walkable(ch: u8) -> bool {
        is_walkable(ch)
    }

    /// Evenly spaced hanging poses along every wall face that looks onto
    /// floor (perimeter walls and both faces of each partition), `spacing`
    /// metres apart, each `standoff` metres off the wall surface, one row per
    /// entry of `heights` (centre height in metres). A pose on a wall too
    /// short for its row, behind another wall, or within a picture's width of
    /// trim (a pilaster, a door) is left out. Deterministic order: row by
    /// row, walls in chunk order. A host that hangs pictures itself
    /// (view-only mode) can take the first `n`.
    pub fn hang_slots(&self, spacing: f32, heights: &[f32], standoff: f32) -> Vec<HangPose> {
        let mut slots = Vec::new();
        for &height in heights {
            for chunk in self.chunks.iter().filter(|c| c.kind == ChunkKind::Wall) {
                let along_x = chunk.size.x > chunk.size.z;
                let length = if along_x { chunk.size.x } else { chunk.size.z };
                let half_thick = if along_x { chunk.size.z } else { chunk.size.x } / 2.0;
                // Short stubs (door jambs) hold nothing, nor a wall that
                // stops below the row.
                if length < spacing || chunk.center.y + chunk.size.y / 2.0 < height + 0.5 {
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
                        let position = Vec3::new(chunk.center.x, height, chunk.center.z)
                            + along
                            + normal * (half_thick + standoff);
                        if self.blocked(position) {
                            continue;
                        }
                        slots.push(HangPose {
                            position,
                            rotation: facing_rotation(normal),
                        });
                    }
                }
            }
        }
        slots
    }

    /// True if a picture hung at `p` would be inside another wall or
    /// within reach of trim.
    fn blocked(&self, p: Vec3) -> bool {
        self.chunks.iter().any(|c| {
            let margin = match c.kind {
                ChunkKind::Wall => 0.0,
                ChunkKind::Trim => TRIM_CLEARANCE,
                _ => return false,
            };
            let d = (p - c.center).abs() - c.size / 2.0;
            d.max_element() < margin
        })
    }

    fn is_floor_at(&self, x: f32, z: f32) -> bool {
        let col = (x / GRID + self.center_col + 0.5).floor() as i32;
        let row = (z / GRID + self.center_row + 0.5).floor() as i32;
        is_walkable(self.cell_at(col, row))
    }
}

/// How close to trim a hang slot's centre may come: half a one-metre
/// picture and a hand's width.
const TRIM_CLEARANCE: f32 = 0.6;

/// A lantern's well above `wall_height`: an upstand round the opening, the
/// beams between bays, and its roof.
fn push_lantern(chunks: &mut Vec<Chunk>, l: Lantern, wall_height: f32) {
    let rise = l.height - wall_height;
    let mid = wall_height + rise / 2.0;
    let t = WALL_THICK;
    let mut push = |center: Vec3, size: Vec3| {
        chunks.push(Chunk {
            kind: ChunkKind::Ceiling,
            area: Area::Ceiling,
            center,
            size,
        });
    };
    let (hx, hz) = (l.sx / 2.0, l.sz / 2.0);
    for side in [-1.0_f32, 1.0] {
        push(
            Vec3::new(l.cx, mid, l.cz + side * (hz + t / 2.0)),
            Vec3::new(l.sx + 2.0 * t, rise, t),
        );
        push(
            Vec3::new(l.cx + side * (hx + t / 2.0), mid, l.cz),
            Vec3::new(t, rise, l.sz),
        );
    }
    let bay = (l.sx - (l.bays - 1) as f32 * l.beam) / l.bays as f32;
    for b in 1..l.bays {
        let x = l.cx - hx + b as f32 * (bay + l.beam) - l.beam / 2.0;
        push(Vec3::new(x, mid, l.cz), Vec3::new(l.beam, rise, l.sz));
    }
    push(
        Vec3::new(l.cx, l.height + t / 2.0, l.cz),
        Vec3::new(l.sx + 2.0 * t, t, l.sz + 2.0 * t),
    );
}

/// A room cell's glazed field split into panes, row by row, around its
/// centre on the ceiling.
fn cell_panes(c: Vec3) -> impl Iterator<Item = CeilingPanel> {
    let step = ROOM_FIELD / ROOM_PANES as f32;
    let half = Vec2::splat((step - ROOM_MULLION) / 2.0);
    let at = move |i: u32| -ROOM_FIELD / 2.0 + (i as f32 + 0.5) * step;
    (0..ROOM_PANES).flat_map(move |k| {
        (0..ROOM_PANES).map(move |i| CeilingPanel {
            center: Vec3::new(c.x + at(i), c.y, c.z + at(k)),
            half,
        })
    })
}

/// A lantern's panes, bay by bay, row by row: its glazing, which lights the
/// space ([533]).
fn lantern_panes(l: Lantern) -> Vec<CeilingPanel> {
    let bay = (l.sx - (l.bays - 1) as f32 * l.beam) / l.bays as f32;
    let (nx, nz) = l.panes;
    let (px, pz) = (bay / nx as f32, l.sz / nz as f32);
    let half = Vec2::new(px - l.mullion, pz - l.mullion) / 2.0;
    let mut panes = Vec::new();
    for b in 0..l.bays {
        let x0 = l.cx - l.sx / 2.0 + b as f32 * (bay + l.beam);
        for k in 0..nz {
            for i in 0..nx {
                panes.push(CeilingPanel {
                    center: Vec3::new(
                        x0 + (i as f32 + 0.5) * px,
                        l.height - PANEL_DROP,
                        l.cz - l.sz / 2.0 + (k as f32 + 0.5) * pz,
                    ),
                    half,
                });
            }
        }
    }
    panes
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
    fn a_panel_hangs_under_every_walkable_cell() {
        let level = Level::compile();
        let panels = level.ceiling_panels();
        assert_eq!(panels.len(), level.walkable_cells().len());
        let first = level.walkable_cells()[0];
        let (x, z) = level.cell_to_world(first.col, first.row);
        assert_eq!(panels[0].center, Vec3::new(x, 5.97, z));
        assert!(panels.iter().all(|p| p.half == Vec2::splat(1.65)));
    }

    #[test]
    fn the_rooms_ceiling_is_drawn_as_panes_inside_each_cell() {
        let level = Level::compile();
        let (panels, panes) = (level.ceiling_panels(), level.ceiling_panes());
        let n = (ROOM_PANES * ROOM_PANES) as usize;
        assert_eq!(panes.len(), panels.len() * n);
        for (panel, cell) in panels.iter().zip(panes.chunks(n)) {
            for pane in cell {
                assert_eq!(pane.center.y, panel.center.y);
                // Inside the cell's field, the beams over its edges left bare.
                for (d, h) in [
                    ((pane.center.x - panel.center.x).abs(), pane.half.x),
                    ((pane.center.z - panel.center.z).abs(), pane.half.y),
                ] {
                    assert!(d + h <= ROOM_FIELD / 2.0 - ROOM_MULLION / 2.0 + 1e-4);
                }
            }
        }
        // The hall draws its panels as they are.
        let hall = Level::of(Space::Hall);
        assert_eq!(hall.ceiling_panes(), hall.ceiling_panels().as_slice());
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
        for c in Space::ALL
            .map(Level::of)
            .iter()
            .flat_map(|level| level.chunks().to_vec())
            .filter(|c| c.kind == ChunkKind::Wall)
        {
            assert!(
                c.size.y > 0.5,
                "wall at {:?} has no usable height",
                c.center
            );
        }
    }

    #[test]
    fn walkable_surfaces_do_not_overlap_or_float() {
        for space in Space::ALL {
            surfaces_do_not_overlap_or_float(&Level::of(space));
        }
    }

    fn surfaces_do_not_overlap_or_float(level: &Level) {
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
        for space in Space::ALL {
            reachable_from_spawn(&Level::of(space));
        }
    }

    fn reachable_from_spawn(level: &Level) {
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
        for (space, edges, partitions) in [(Space::Room, 28, 7), (Space::Hall, 30, 4)] {
            let level = Level::of(space);
            let mut void_edges = 0;
            for c in level.walkable_cells() {
                for (dc, dr) in DIRS {
                    if !is_walkable(level.cell_at(c.col + dc, c.row + dr)) {
                        void_edges += 1;
                    }
                }
            }
            assert_eq!(void_edges, edges, "{space:?}");
            let walls = level.chunks().iter().filter(|c| c.kind == ChunkKind::Wall);
            assert_eq!(walls.count(), edges + partitions);
        }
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

    // --- The skylit hall ([532]) -------------------------------------------

    #[test]
    fn spaces_round_trip_their_slugs() {
        for space in Space::ALL {
            assert_eq!(Space::from_slug(space.slug()), Some(space));
            assert_eq!(Space::ALL[space.index()], space);
            assert_eq!(Level::of(space).space(), space);
        }
        assert_eq!(Space::from_slug("corridor"), None);
        assert_eq!(Space::default(), Space::Room);
    }

    #[test]
    fn the_hall_is_ten_by_five_cells_eight_and_a_half_metres_high() {
        let level = Level::of(Space::Hall);
        assert_eq!(level.walkable_cells().len(), 50);
        assert_eq!(level.wall_height(), 8.5);
        // The pile area is the hall less a cell all round, on the origin.
        let room = level.room();
        assert_eq!((room.width, room.depth, room.height), (32.0, 12.0, 8.5));
        assert_eq!(level.cell_to_world(1, 1), (-18.0, -8.0));
        assert_eq!(level.cell_to_world(10, 5), (18.0, 8.0));
        // Every perimeter wall runs floor to ceiling.
        let walls: Vec<&Chunk> = level
            .chunks()
            .iter()
            .filter(|c| c.kind == ChunkKind::Wall && c.size.y == 8.5)
            .collect();
        assert!(walls.len() >= 30);
        // Floor to wall: the interior is 39.2 × 19.2 m.
        let inner_x = walls
            .iter()
            .map(|c| c.center.x.abs() - c.size.x / 2.0)
            .fold(0.0_f32, f32::max);
        assert!((inner_x - 19.6).abs() < 1e-4, "{inner_x}");
    }

    #[test]
    fn the_hall_has_a_lantern_of_two_glazed_bays_up_to_its_roof() {
        let level = Level::of(Space::Hall);
        let panes = level.ceiling_panels();
        assert_eq!(panes.len(), 98);
        for pane in &panes {
            assert!((pane.center.y - (LANTERN_HEIGHT - PANEL_DROP)).abs() < 1e-5);
            assert!(pane.center.x.abs() < 11.0 && pane.center.z.abs() < 5.25);
            assert!(pane.half.x > 0.6 && pane.half.x < 0.8 && pane.half.y > 0.6);
        }
        // Two bays: no pane over the beam at x = 0.
        assert!(panes.iter().all(|p| p.center.x.abs() > 0.3 + p.half.x));
        assert_eq!(panes.iter().filter(|p| p.center.x < 0.0).count(), 49);
        // The ceiling has a hole where the lantern is, and a roof above it.
        let ceilings: Vec<&Chunk> = level
            .chunks()
            .iter()
            .filter(|c| c.kind == ChunkKind::Ceiling)
            .collect();
        let over = |x: f32, z: f32| {
            ceilings
                .iter()
                .filter(|c| {
                    (x - c.center.x).abs() < c.size.x / 2.0
                        && (z - c.center.z).abs() < c.size.z / 2.0
                        && c.center.y - c.size.y / 2.0 > 1.0
                })
                .map(|c| c.center.y - c.size.y / 2.0)
                .fold(f32::INFINITY, f32::min)
        };
        assert_eq!(over(5.0, 1.0), LANTERN_HEIGHT);
        assert_eq!(over(15.0, 1.0), 8.5);
        assert_eq!(over(5.0, 7.0), 8.5);
    }

    #[test]
    fn the_hall_divider_is_a_t_that_stops_short_of_the_ceiling() {
        let level = Level::of(Space::Hall);
        let t: Vec<&Chunk> = level
            .chunks()
            .iter()
            .filter(|c| c.kind == ChunkKind::Wall && c.size.y == DIVIDER_HEIGHT)
            .collect();
        assert_eq!(t.len(), 2);
        let (bar, stem) = (t[0], t[1]);
        assert_eq!(level.room().keep_out, &HALL_DIVIDER);
        assert_eq!((bar.size.x, bar.center.z), (17.0, 3.0));
        // The stem meets the bar's north face and runs 6 m north from its
        // far side, to 3 m north of the centre line.
        assert!((stem.center.z + stem.size.z / 2.0 - (3.0 - WALL_THICK / 2.0)).abs() < 1e-5);
        assert!((stem.center.z - stem.size.z / 2.0 + 3.0).abs() < 1e-5);
    }

    #[test]
    fn the_hall_spawns_by_the_west_door_looking_east() {
        let level = Level::of(Space::Hall);
        let ((x, z), yaw) = level.spawn();
        assert!(x < -15.0 && z.abs() < 1.0);
        let forward = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        assert!((forward - Vec3::X).length() < 1e-5);
        assert!(level.is_floor_at(x, z));
        assert_eq!(level.room().spawn, (x, z));
        // The room still starts where it always did.
        assert_eq!(Level::compile().spawn(), ((0.0, 8.0), 0.0));
    }

    #[test]
    fn hall_slots_hang_on_walls_and_clear_the_trim() {
        let level = Level::of(Space::Hall);
        let slots = level.hang_slots(1.5, &[1.6, 2.9, 4.2], 0.045);
        assert!(slots.len() >= 150, "only {} slots", slots.len());
        let trim: Vec<&Chunk> = level
            .chunks()
            .iter()
            .filter(|c| c.kind == ChunkKind::Trim)
            .collect();
        assert_eq!(trim.len(), 9);
        for s in &slots {
            let front = s.rotation * Vec3::Z;
            let ahead = s.position + front * 0.5;
            assert!(level.is_floor_at(ahead.x, ahead.z), "{s:?}");
            assert!(!level.blocked(s.position), "{s:?}");
            // Right behind it is a wall it hangs on.
            let behind = s.position - front * 0.1;
            assert!(
                level
                    .chunks()
                    .iter()
                    .filter(|c| c.kind == ChunkKind::Wall)
                    .any(|c| ((behind - c.center).abs() - c.size / 2.0).max_element() < 0.0),
                "{s:?}"
            );
        }
        // Both faces of both arms of the divider hold pictures.
        let on_divider = slots
            .iter()
            .filter(|s| s.position.y < DIVIDER_HEIGHT && s.position.x.abs() < 13.0)
            .filter(|s| (s.position.z - 3.0).abs() < 0.5 || (s.position.x + 3.5).abs() < 0.5)
            .count();
        assert!(on_divider >= 30, "{on_divider}");
    }
}
