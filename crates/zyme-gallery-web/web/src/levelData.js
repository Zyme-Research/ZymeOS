// -----------------------------------------------------------------------------
// Data-driven level definition.
//
// The gallery is hand-authored as a cell grid (LAYOUT_MAP) that a compiler
// (compileLevel) expands into a flat array of primitive, axis-aligned box
// CHUNKS. That chunk array is the actual level format — deliberately
// pre-figuring the future level editor's chunk system: buildLevel() (level.js)
// turns each chunk into a mesh + static collider, and scripts/validate-level.js
// checks the very same array. A future editor would emit identical chunk data.
//
// This module is PURE: no three.js / Rapier / DOM imports, only data and the
// geometry maths that turns cells into boxes. That keeps it importable in plain
// Node for headless validation.
//
// --- Chunk format (recorded) --------------------------------------------------
//   { type, area, cx, cy, cz, sx, sy, sz }
//     type : 'floor' | 'ceiling' | 'wall' | 'platform' | 'step'
//     area : texture tag — 'spawn' | 'gallery' | 'corridor' | 'platform' |
//            'ramp' | 'ceiling'
//     cx,cy,cz : box CENTRE in metres (world space)
//     sx,sy,sz : box SIZE in metres, on X / Y / Z
//   Every chunk is an axis-aligned box (no rotation field), so every wall face
//   is vertical and hence hangable by the [06] wall detector (|normal.y| < 0.5).
// -----------------------------------------------------------------------------

export const GRID = 4; // metres per grid cell
export const WALL_HEIGHT = 6; // interior height: floor top (y=0) → ceiling
export const WALL_THICK = 0.4; // wall / floor / ceiling slab thickness
export const PLATFORM_H = 2; // raised-platform height (climbed via stairs)

const STAIR_STEPS = 6; // steps per ramp cell (rise 2m / 6 ≈ 0.33m per step —
// under the player controller's 0.4m autostep, so ramps are walkable with no
// change to player.js)
const STEP_H = PLATFORM_H / STAIR_STEPS;

// Cell legend:
//   '#' void / solid          '.' gallery-room floor (y=0, open rooms)
//   'S' spawn-room floor       'c' corridor floor (y=0, tight 1-cell passages)
//   'P' raised platform (y=2)  'r' ramp / stairs (bridges y=0 → y=2)
//
// Rows run north (top, −z) → south (bottom, +z); columns run west (−x) → east.
// The spawn room ('S' block) is centred on the world origin (see spawnBounds),
// so the piles ([04], which read ROOM below) and the player spawn (player.js,
// z = 8, facing −z into the gallery) land exactly where they did before.
//
// The footprint is a single rectangular building (~32×24m — about the old
// spawn-room scale), NOT a sprawling labyrinth. Interior division is done with
// thin freestanding PARTITIONS (below), which are real 0.4m walls, rather than
// with 4m-wide void cells (which would read as wasteful double walls). So the
// grid here is almost all open floor: a central spawn block ('S', → ROOM) sitting
// in one big hall of open gallery floor. The broken-up side rooms come from
// PARTITIONS. (The compiler still supports raised platforms 'P' and stair ramps
// 'r' for future levels; this one is deliberately single-level.)
export const LAYOUT_MAP = [
  '##########', // 0
  '#........#', // 1  ┐ open gallery floor wrapping the spawn block
  '#........#', // 2  ┘
  '#..SSSS..#', // 3  ┐
  '#..SSSS..#', // 4  │ spawn block ('S') — holds the piles; its centre is the
  '#..SSSS..#', // 5  ┘ world origin. Everything else is open gallery floor.
  '#........#', // 6    south strip (player spawns here at z=8, facing north)
  '##########', // 7
];

// Interior partition walls — the "floorplan". Thin (WALL_THICK) freestanding
// walls that carve the single hall into broken-up spaces while leaving long
// sight lines through the open middle. Two of them enclose a pair of small side
// rooms on the west (each with a doorway gap so the room stays reachable — the
// connectivity validator only sees the open floor cells, so doorways are
// hand-guaranteed here), the rest are central "fins" a big work can hang on and
// be seen around. cx/cz = centre in metres; sx/sz = footprint (one axis is the
// wall length, the other WALL_THICK). Walls run within the ~[-16,16]×[-14,10]
// floor footprint.
export const PARTITIONS = [
  // West side rooms — east wall at x=-8, split into two ~8×8m rooms by a divider
  // at z=-6, closed off to the south at z=2. Two 2m doorway gaps open each room
  // to the hall (north door z≈-10, south door z≈-2).
  { area: 'gallery', cx: -8, cz: -12.5, sx: WALL_THICK, sz: 3 }, // east wall (N of north door)
  { area: 'gallery', cx: -8, cz: -6, sx: WALL_THICK, sz: 6 }, // east wall (between doors)
  { area: 'gallery', cx: -8, cz: 0.5, sx: WALL_THICK, sz: 3 }, // east wall (S of south door)
  { area: 'gallery', cx: -12, cz: -6, sx: 8, sz: WALL_THICK }, // divider between the two rooms
  { area: 'gallery', cx: -12, cz: 2, sx: 8, sz: WALL_THICK }, // south wall closing the SW room
  // Central fins in the open hall — break sight lines, hangable both faces.
  { area: 'gallery', cx: 2, cz: -8, sx: 6, sz: WALL_THICK }, // north-hall fin (E–W)
  { area: 'gallery', cx: 10, cz: 2, sx: WALL_THICK, sz: 6 }, // SE-hall fin (N–S)
];

const VOID = '#';
const WALKABLE = new Set(['S', '.', 'c', 'P', 'r']);
const AREA = { S: 'spawn', '.': 'gallery', c: 'corridor', P: 'platform', r: 'ramp' };
const ELEV = { S: 0, '.': 0, c: 0, P: PLATFORM_H, r: 0 };
const DIRS = [
  [1, 0],
  [-1, 0],
  [0, 1],
  [0, -1],
];

function cellAt(col, row) {
  if (row < 0 || row >= LAYOUT_MAP.length) return VOID;
  const line = LAYOUT_MAP[row];
  if (col < 0 || col >= line.length) return VOID;
  return line[col];
}

// Bounding box of the spawn-room cells, used to centre the world on the spawn
// room (so piles.js's ROOM-derived bounds and the player spawn stay valid).
function spawnBounds() {
  let minC = Infinity;
  let maxC = -Infinity;
  let minR = Infinity;
  let maxR = -Infinity;
  for (let r = 0; r < LAYOUT_MAP.length; r++) {
    for (let c = 0; c < LAYOUT_MAP[r].length; c++) {
      if (LAYOUT_MAP[r][c] === 'S') {
        minC = Math.min(minC, c);
        maxC = Math.max(maxC, c);
        minR = Math.min(minR, r);
        maxR = Math.max(maxR, r);
      }
    }
  }
  return { minC, maxC, minR, maxR };
}

const SB = spawnBounds();
const CENTER_COL = (SB.minC + SB.maxC) / 2;
const CENTER_ROW = (SB.minR + SB.maxR) / 2;

/** World-space centre (metres) of a grid cell. */
export function cellToWorld(col, row) {
  return { x: (col - CENTER_COL) * GRID, z: (row - CENTER_ROW) * GRID };
}

// Spawn-room interior bounds, in the shape piles.js ([04]) already imports.
// Derived from the 'S' block so the piles fill exactly the empty spawn room and
// nothing is hand-placed. Centred on the origin.
export const ROOM = {
  width: (SB.maxC - SB.minC + 1) * GRID,
  depth: (SB.maxR - SB.minR + 1) * GRID,
  height: WALL_HEIGHT,
  wallThickness: WALL_THICK,
};

// Emit the staircase for one ramp cell: STAIR_STEPS solid boxes rising from y=0
// (the ground side) to y=PLATFORM_H (the platform side). `hi` is the unit grid
// direction toward the platform neighbour.
function pushStairs(chunks, area, cx, cz, hi) {
  const [dc, dr] = hi;
  const tread = GRID / STAIR_STEPS;
  for (let i = 0; i < STAIR_STEPS; i++) {
    const topY = (i + 1) * STEP_H;
    // Step i sits `along` metres from the cell centre toward the high (hi) side;
    // i = 0 is the lowest step, on the side opposite hi.
    const along = -(GRID / 2) + (i + 0.5) * tread;
    chunks.push({
      type: 'step',
      area,
      cx: cx + dc * along,
      cy: topY / 2,
      cz: cz + dr * along,
      sx: dc !== 0 ? tread : GRID,
      sy: topY,
      sz: dr !== 0 ? tread : GRID,
    });
  }
}

/**
 * Compile the cell grid into the flat array of primitive box chunks.
 * Deterministic and pure. This is the level's data-driven representation.
 * @returns {{type:string,area:string,cx:number,cy:number,cz:number,sx:number,sy:number,sz:number}[]}
 */
export function compileLevel() {
  const chunks = [];

  for (let r = 0; r < LAYOUT_MAP.length; r++) {
    for (let c = 0; c < LAYOUT_MAP[r].length; c++) {
      const ch = cellAt(c, r);
      if (!WALKABLE.has(ch)) continue;

      const area = AREA[ch];
      const elev = ELEV[ch];
      const { x: cx, z: cz } = cellToWorld(c, r);

      // --- Walkable surface -------------------------------------------------
      if (ch === 'P') {
        // Solid platform box from the ground plane up to its walkable top.
        chunks.push({
          type: 'platform',
          area,
          cx,
          cy: PLATFORM_H / 2,
          cz,
          sx: GRID,
          sy: PLATFORM_H,
          sz: GRID,
        });
      } else if (ch === 'r') {
        // Stairs rise toward the adjacent platform cell.
        let hi = [0, -1];
        for (const [dc, dr] of DIRS) {
          if (cellAt(c + dc, r + dr) === 'P') {
            hi = [dc, dr];
            break;
          }
        }
        pushStairs(chunks, area, cx, cz, hi);
      } else {
        // Ground floor slab, top face at y = 0.
        chunks.push({
          type: 'floor',
          area,
          cx,
          cy: -WALL_THICK / 2,
          cz,
          sx: GRID,
          sy: WALL_THICK,
          sz: GRID,
        });
      }

      // --- Ceiling (uniform, over every walkable cell) ----------------------
      chunks.push({
        type: 'ceiling',
        area: 'ceiling',
        cx,
        cy: WALL_HEIGHT + WALL_THICK / 2,
        cz,
        sx: GRID,
        sy: WALL_THICK,
        sz: GRID,
      });

      // --- Perimeter walls --------------------------------------------------
      // A wall is generated on any edge that faces a void / off-map cell. Edges
      // between two walkable cells are left open — that is how corridors join
      // rooms (the opening is exactly the corridor's width). Elevation changes
      // between walkable cells (platform vs ground) need no wall: the platform
      // box's own vertical side provides the face.
      for (const [dc, dr] of DIRS) {
        if (WALKABLE.has(cellAt(c + dc, r + dr))) continue;
        const h = WALL_HEIGHT - elev;
        chunks.push({
          type: 'wall',
          area,
          cx: cx + dc * (GRID / 2 - WALL_THICK / 2),
          cy: elev + h / 2,
          cz: cz + dr * (GRID / 2 - WALL_THICK / 2),
          sx: dc !== 0 ? WALL_THICK : GRID,
          sy: h,
          sz: dr !== 0 ? WALL_THICK : GRID,
        });
      }
    }
  }

  // --- Freestanding central-piece partitions --------------------------------
  for (const p of PARTITIONS) {
    chunks.push({
      type: 'wall',
      area: p.area,
      cx: p.cx,
      cy: WALL_HEIGHT / 2,
      cz: p.cz,
      sx: p.sx,
      sy: WALL_HEIGHT,
      sz: p.sz,
    });
  }

  return chunks;
}

// --- Introspection helpers (used by the headless validator) ------------------

/** All walkable cells as {col,row,ch,area,elev}. */
export function walkableCells() {
  const cells = [];
  for (let r = 0; r < LAYOUT_MAP.length; r++) {
    for (let c = 0; c < LAYOUT_MAP[r].length; c++) {
      const ch = cellAt(c, r);
      if (WALKABLE.has(ch)) cells.push({ col: c, row: r, ch, area: AREA[ch], elev: ELEV[ch] });
    }
  }
  return cells;
}

/** The (col,row) of a spawn-room cell, for connectivity BFS. */
export function spawnCell() {
  return { col: Math.round(CENTER_COL), row: Math.round(CENTER_ROW) };
}

export { cellAt, WALKABLE };
