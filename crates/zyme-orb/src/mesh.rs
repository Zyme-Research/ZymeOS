//! What the GPU is handed, worked out without one: the tile's cells as a
//! table of edges and arcs (a row a cell, for the fragment shader to measure
//! against), the cells in view each with the rectangle that covers it, and
//! which texture layer holds which picture. There is no mesh of triangles:
//! `world.js`'s fan from each cell's middle is what showed through the
//! emboss as facets.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use crate::orb::Orb;
use crate::outline::SOFT;
use crate::tile::{Cell, Tile};

/// The table's texture: a row a cell, [`TABLE_WIDTH`] texels wide. *A
/// texture and not a uniform array, because the device is held to wgpu's
/// downlevel limits (a 16 KB uniform), and not per instance, because a cell
/// has as many edges as it has.*
pub const TABLE_WIDTH: u32 = 64;
pub const TABLE_ROWS: u32 = 128;
/// The most corners a row has room for: one texel for the cell, two a
/// corner. A voronoi cell here has a dozen at most.
const MOST_CORNERS: usize = (WIDTH - 1) / 2;
const WIDTH: usize = TABLE_WIDTH as usize;

/// One cell of one tile, as the vertex shader takes it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Placed {
    /// The rectangle that covers it in the window, in pixels: its top-left
    /// and bottom-right corners.
    pub rect: [f32; 4],
    pub offset: [f32; 2],
    /// 1 for the hovered cell.
    pub dim: f32,
    /// The picture's texture layer, or -1 while it loads.
    pub layer: i32,
    /// The cell's row in the table, and how many corners it has there.
    pub cell: [u32; 2],
}

/// `cells.wgsl`'s `Globals`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Globals {
    pub view: [f32; 2],
    pub scale: f32,
    pub bow: f32,
    pub emboss: f32,
    pub width: f32,
    pub light: [f32; 2],
    pub soft: f32,
    /// The struct is as long as the shader's, which ends on its widest
    /// member's boundary.
    pub unused: f32,
}

/// The way the light travels across the window, y down: from the top left.
/// The shader makes it one long.
const LIGHT: [f32; 2] = [1.0, 1.0];

/// What one frame draws.
pub struct Scene {
    pub globals: Globals,
    /// The cells in view.
    pub placed: Vec<Placed>,
}

fn corners(cell: &Cell) -> usize {
    cell.corners.len().min(MOST_CORNERS)
}

/// The orb as a frame: each cell in view with its picture's layer (none
/// while it loads) and the hovered one dimmed. The panel, the menu and the
/// status are Slint's, over the picture this is drawn into.
pub fn scene(orb: &Orb, layers: &mut Layers) -> Scene {
    let placed = orb
        .instances
        .iter()
        .enumerate()
        .filter_map(|(index, instance)| {
            let cell = orb.tile.cells.get(instance.cell as usize).filter(|_| instance.cell < TABLE_ROWS)?;
            Some(Placed {
                rect: orb.view.rect(cell, instance.offset),
                offset: instance.offset,
                dim: if orb.hovered == Some(index) { 1.0 } else { 0.0 },
                layer: orb.picture(instance).and_then(|picture| layers.layer(picture)).map_or(-1, |layer| layer as i32),
                cell: [instance.cell, corners(cell) as u32],
            })
        })
        .collect();
    Scene {
        globals: Globals {
            view: [orb.view.width, orb.view.height],
            scale: orb.view.scale(),
            bow: orb.view.bow,
            emboss: orb.look.emboss,
            width: orb.look.width,
            light: LIGHT,
            soft: SOFT,
            unused: 0.0,
        },
        placed,
    }
}

/// The tile's cells as the fragment shader reads them: whole rows of
/// [`TABLE_WIDTH`] texels, a cell each.
pub struct Table {
    pub texels: Vec<[f32; 4]>,
    pub rows: u32,
}

/// Each cell's row: first the middle of its box, one over the box's longer
/// side (the picture is a square about the middle, as wide as that, so it
/// covers the cell) and one over its depth; then two texels a corner, the
/// edge that leaves it (normal, limit) with its arc's radius, and its arc's
/// centre with the next corner's.
pub fn table(tile: &Tile) -> Table {
    let rows = tile.cells.len().min(TABLE_ROWS as usize);
    let mut texels = vec![[0.0; 4]; rows * WIDTH];
    for (cell, row) in tile.cells.iter().zip(texels.as_chunks_mut::<WIDTH>().0) {
        let longer = (cell.max[0] - cell.min[0]).max(cell.max[1] - cell.min[1]).max(f32::EPSILON);
        row[0] = [
            (cell.min[0] + cell.max[0]) / 2.0,
            (cell.min[1] + cell.max[1]) / 2.0,
            1.0 / longer,
            1.0 / cell.depth.max(f32::EPSILON),
        ];
        let count = corners(cell);
        for (index, corner) in cell.corners.iter().take(count).enumerate() {
            let next = cell.corners[(index + 1) % count].centre;
            row[1 + 2 * index] = [corner.normal[0], corner.normal[1], corner.limit, corner.radius];
            row[2 + 2 * index] = [corner.centre[0], corner.centre[1], next[0], next[1]];
        }
    }
    Table { texels, rows: rows as u32 }
}

/// Which picture is in which texture layer: a bounded cache. A picture
/// needed when every layer is taken replaces the one unused longest, never
/// one in view.
pub struct Layers {
    /// The picture in each layer, and the frame it was last in view.
    held: Vec<Option<(usize, u64)>>,
    of: HashMap<usize, u32>,
    frame: u64,
}

impl Layers {
    pub fn new(capacity: u32) -> Self {
        Layers { held: vec![None; capacity as usize], of: HashMap::new(), frame: 0 }
    }

    /// A new frame: what [`Layers::layer`] finds from here on is in view.
    pub fn begin(&mut self) {
        self.frame += 1;
    }

    /// The layer holding `picture`, marked as in view.
    pub fn layer(&mut self, picture: usize) -> Option<u32> {
        let layer = *self.of.get(&picture)?;
        if let Some(Some((_, seen))) = self.held.get_mut(layer as usize) {
            *seen = self.frame;
        }
        Some(layer)
    }

    /// A layer for `picture`, which has just loaded: a free one, else the
    /// one out of view longest. `None` when every layer is in view.
    pub fn place(&mut self, picture: usize) -> Option<u32> {
        if let Some(layer) = self.layer(picture) {
            return Some(layer);
        }
        let free = self.held.iter().position(Option::is_none);
        let layer = free.or_else(|| {
            let oldest = self.held.iter().enumerate().filter_map(|(layer, held)| held.map(|(_, seen)| (seen, layer)));
            oldest.filter(|&(seen, _)| seen < self.frame).min().map(|(_, layer)| layer)
        })?;
        if let Some((old, _)) = self.held[layer].replace((picture, self.frame)) {
            self.of.remove(&old);
        }
        self.of.insert(picture, layer as u32);
        Some(layer as u32)
    }

    /// The folder changed and pictures moved in its list: each held one
    /// follows `to` to its new index, and a layer whose picture is gone is
    /// free again.
    pub fn remap(&mut self, to: impl Fn(usize) -> Option<usize>) {
        self.of.clear();
        for (layer, held) in self.held.iter_mut().enumerate() {
            *held = held.and_then(|(picture, seen)| Some((to(picture)?, seen)));
            if let Some((picture, _)) = held {
                self.of.insert(*picture, layer as u32);
            }
        }
    }

    /// How many pictures are held.
    pub fn count(&self) -> usize {
        self.of.len()
    }

    /// How many more pictures could be placed this frame: the layers free or
    /// out of view.
    pub fn room(&self) -> usize {
        self.held.iter().filter(|held| held.is_none_or(|(_, seen)| seen < self.frame)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{Control, Look};
    use crate::tile::{Params, generate};

    #[test]
    fn each_cell_is_a_row_of_its_edges_and_arcs() {
        let tile = generate(Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 });
        let table = table(&tile);
        assert_eq!((table.rows, table.texels.len()), (28, 28 * WIDTH));
        for (cell, row) in tile.cells.iter().zip(table.texels.as_chunks::<WIDTH>().0) {
            // The picture covers the cell: its box's longer side runs the
            // whole picture, the shorter stays inside it.
            let [mid_x, mid_y, over_longer, over_depth] = row[0];
            let (wide, high) = (cell.max[0] - cell.min[0], cell.max[1] - cell.min[1]);
            assert!((wide.max(high) * over_longer - 1.0).abs() < 1e-4);
            assert!((mid_x - cell.min[0] - wide / 2.0).abs() < 1e-3 && (mid_y - cell.min[1] - high / 2.0).abs() < 1e-3);
            assert!((cell.depth * over_depth - 1.0).abs() < 1e-4 && cell.depth > 10.0);
            let count = cell.corners.len();
            for (index, corner) in cell.corners.iter().enumerate() {
                let [nx, ny, limit, radius] = row[1 + 2 * index];
                assert_eq!(([nx, ny], limit, radius), (corner.normal, corner.limit, corner.radius));
                let [x, y, next_x, next_y] = row[2 + 2 * index];
                assert_eq!(([x, y], [next_x, next_y]), (corner.centre, cell.corners[(index + 1) % count].centre));
            }
            // The rest of the row is empty.
            assert!(row[1 + 2 * count..].iter().all(|texel| *texel == [0.0; 4]));
        }
    }

    #[test]
    fn any_tile_the_panel_can_ask_for_fits_the_table() {
        // The most cells, the least and the most gap and roundness, a
        // spread of seeds: no tile has more cells than the table has rows,
        // no cell more corners than a row has room for.
        let most_cells = Control::Cells.range().1;
        for seed in [0u32, 1, 7, 99, 4752, 9999] {
            for cells in [6.0, 28.0, most_cells] {
                for (round, gap) in [(0.0, 0.0), (1.0, 30.0), (0.85, 4.0)] {
                    let look = Look { seed: seed as f32, cells, round, gap, ..Look::default() };
                    let tile = generate(look.tile(1000));
                    assert!(tile.cells.len() <= TABLE_ROWS as usize, "{look:?}: {} cells", tile.cells.len());
                    for cell in &tile.cells {
                        assert!((3..=MOST_CORNERS).contains(&cell.corners.len()), "{look:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_layers_are_a_bounded_cache() {
        let mut layers = Layers::new(3);
        layers.begin();
        assert_eq!(layers.layer(10), None);
        assert_eq!((layers.place(10), layers.place(11), layers.place(12)), (Some(0), Some(1), Some(2)));
        // Full, and all three in view this frame: nothing gives way.
        assert_eq!(layers.place(13), None);
        assert_eq!(layers.place(11), Some(1), "already held");
        // Next frame only 10 and 12 are in view: 11 gives way.
        layers.begin();
        assert_eq!((layers.layer(10), layers.layer(12)), (Some(0), Some(2)));
        assert_eq!(layers.place(13), Some(1));
        assert_eq!(layers.layer(11), None);
        assert_eq!((layers.count(), layers.room()), (3, 0));
        // Of two out of view, the one unseen longer goes first.
        layers.begin();
        assert_eq!(layers.layer(13), Some(1));
        layers.begin();
        layers.begin();
        assert_eq!(layers.layer(10), Some(0));
        assert_eq!(layers.room(), 2);
        assert_eq!(layers.place(14), Some(2), "12 was last seen before 13");
        assert_eq!(layers.place(15), Some(1));
        assert_eq!(layers.place(16), None);
    }

    #[test]
    fn the_layers_follow_their_pictures_when_the_folder_changes() {
        let mut layers = Layers::new(3);
        layers.begin();
        assert_eq!((layers.place(0), layers.place(1), layers.place(2)), (Some(0), Some(1), Some(2)));
        // A picture came in before 1 and picture 2 went.
        layers.remap(|picture| [Some(0), Some(2), None].get(picture).copied().flatten());
        assert_eq!((layers.layer(0), layers.layer(2), layers.layer(1)), (Some(0), Some(1), None));
        assert_eq!(layers.count(), 2);
        assert_eq!(layers.place(1), Some(2), "the freed layer");
    }
}
