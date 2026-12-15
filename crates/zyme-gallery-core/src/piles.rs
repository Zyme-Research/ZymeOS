//! Where fresh canvases go: disorganised piles in the spawn room, ported
//! from `src/piles.js`. Pictures are chunked into piles of 4–6; each pile is
//! either a flat stack on the floor or a row leaning on a wall, at a
//! rejection-sampled spot. Physics then settles them.
//!
//! This module only chooses poses; it creates nothing.

use glam::{Quat, Vec3};

use crate::canvas::canvas_dimensions;
use crate::level::Room;
use crate::rng::Rng;
use crate::source::Picture;

pub const MIN_PILE: usize = 4;
pub const MAX_PILE: usize = 6;
/// Top of the level floor.
pub const FLOOR_Y: f32 = 0.0;
/// Pile centres keep this far from the side walls.
pub const WALL_MARGIN: f32 = 3.5;
/// Minimum spacing between pile centres.
pub const MIN_PILE_DIST: f32 = 2.4;
/// Piles keep this far from the player spawn ([`Room::spawn`]).
pub const PLAYER_CLEARANCE: f32 = 3.0;
/// Pile centres keep this far from a freestanding wall in the pile area
/// ([`Room::keep_out`]: the hall's divider), so no canvas starts inside it.
pub const PARTITION_CLEARANCE: f32 = 1.5;
/// Roughly this share of piles lean on a wall.
pub const LEANING_FRACTION: f32 = 0.4;
/// Vertical gap between flat-stacked layers.
pub const STACK_GAP: f32 = 0.01;
/// Random x/z offset per flat layer.
pub const STACK_JITTER: f32 = 0.09;
/// Gap from the wall face to the first leaning canvas.
pub const WALL_STANDOFF: f32 = 0.35;
/// Each further leaning canvas steps this far off the wall.
pub const LEAN_STEP: f32 = 0.14;
pub const LEAN_MIN: f32 = 0.17;
pub const LEAN_MAX: f32 = 0.30;
/// Height a live-added canvas drops from.
pub const DROP_HEIGHT: f32 = 0.6;
/// Tries before a crowded room takes the last candidate.
const PLACEMENT_TRIES: u32 = 40;

/// Where one canvas starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Index into the pictures handed to [`pile_placements`].
    pub index: usize,
    pub position: Vec3,
    pub rotation: Quat,
}

/// One interior wall face of the spawn room.
#[derive(Debug, Clone, Copy)]
struct WallSlot {
    along_x: bool,
    face: (f32, f32),
    inward: (f32, f32),
    span: f32,
}

fn wall_slots(room: Room) -> [WallSlot; 4] {
    let (half_w, half_d) = (room.width / 2.0, room.depth / 2.0);
    [
        WallSlot {
            along_x: true,
            face: (0.0, -half_d),
            inward: (0.0, 1.0),
            span: half_w,
        },
        WallSlot {
            along_x: true,
            face: (0.0, half_d),
            inward: (0.0, -1.0),
            span: half_w,
        },
        WallSlot {
            along_x: false,
            face: (half_w, 0.0),
            inward: (-1.0, 0.0),
            span: half_d,
        },
        WallSlot {
            along_x: false,
            face: (-half_w, 0.0),
            inward: (1.0, 0.0),
            span: half_d,
        },
    ]
}

/// Far enough from the player spawn and from any freestanding wall.
fn far_from_player(room: Room, x: f32, z: f32) -> bool {
    let (dx, dz) = (x - room.spawn.0, z - room.spawn.1);
    let clear_of_walls = room.keep_out.iter().all(|p| {
        let ox = (x - p.cx).abs() - p.sx / 2.0;
        let oz = (z - p.cz).abs() - p.sz / 2.0;
        ox.max(oz) >= PARTITION_CLEARANCE
    });
    dx * dx + dz * dz >= PLAYER_CLEARANCE * PLAYER_CLEARANCE && clear_of_walls
}

fn far_from_other_piles(x: f32, z: f32, centres: &[(f32, f32)]) -> bool {
    centres.iter().all(|(cx, cz)| {
        let (dx, dz) = (x - cx, z - cz);
        dx * dx + dz * dz >= MIN_PILE_DIST * MIN_PILE_DIST
    })
}

/// Sizes of consecutive piles of 4–6 covering `count` pictures. A pile that
/// would leave 1–3 stragglers takes them instead.
pub fn pile_sizes(count: usize, rng: &mut Rng) -> Vec<usize> {
    let mut sizes = Vec::new();
    let mut done = 0;
    while done < count {
        let remaining = count - done;
        let mut size = rng.range(MIN_PILE as f32, (MAX_PILE + 1) as f32).floor() as usize;
        if remaining > size && remaining - size < MIN_PILE {
            size = remaining;
        }
        let size = size.min(remaining);
        sizes.push(size);
        done += size;
    }
    sizes
}

/// A scattered centre for a floor stack, away from walls, the player spawn
/// and the other piles. Falls back to the last candidate after a bounded
/// number of tries, so a crowded room can never hang.
pub fn pick_floor_centre(room: Room, centres: &[(f32, f32)], rng: &mut Rng) -> (f32, f32) {
    let half_w = room.width / 2.0 - WALL_MARGIN;
    let half_d = room.depth / 2.0 - WALL_MARGIN;
    let mut candidate = (0.0, 0.0);
    for _ in 0..PLACEMENT_TRIES {
        candidate = (rng.range(-half_w, half_w), rng.range(-half_d, half_d));
        if far_from_player(room, candidate.0, candidate.1)
            && far_from_other_piles(candidate.0, candidate.1, centres)
        {
            return candidate;
        }
    }
    candidate
}

fn pick_wall_slot(room: Room, centres: &[(f32, f32)], rng: &mut Rng) -> (WallSlot, (f32, f32)) {
    let slots = wall_slots(room);
    let mut choice = (slots[0], slots[0].face);
    for _ in 0..PLACEMENT_TRIES {
        let slot = slots[rng.index(slots.len())];
        let along = rng.range(-(slot.span - WALL_MARGIN), slot.span - WALL_MARGIN);
        let base = if slot.along_x {
            (along, slot.face.1)
        } else {
            (slot.face.0, along)
        };
        let centre = (base.0 + slot.inward.0, base.1 + slot.inward.1);
        choice = (slot, base);
        if far_from_player(room, centre.0, centre.1)
            && far_from_other_piles(centre.0, centre.1, centres)
        {
            return choice;
        }
    }
    choice
}

/// Face up (thin axis vertical) with a random yaw: three's
/// `Euler(-π/2, yaw, 0, 'YXZ')`.
fn face_up(rng: &mut Rng) -> Quat {
    let yaw = rng.range(-std::f32::consts::PI, std::f32::consts::PI);
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// A flat stack: canvases lie face up, each layer nudged and spun a little.
fn place_flat_stack(
    pictures: &[Picture],
    first: usize,
    centre: (f32, f32),
    rng: &mut Rng,
    out: &mut Vec<Placement>,
) {
    let mut stack_top = 0.0;
    for (offset, picture) in pictures.iter().enumerate() {
        let depth = canvas_dimensions(picture.width, picture.height).z;
        let rotation = face_up(rng);
        let x = centre.0 + rng.range(-STACK_JITTER, STACK_JITTER);
        let y = FLOOR_Y + stack_top + depth / 2.0 + 0.01;
        let z = centre.1 + rng.range(-STACK_JITTER, STACK_JITTER);
        stack_top += depth + STACK_GAP;
        out.push(Placement {
            index: first + offset,
            position: Vec3::new(x, y, z),
            rotation,
        });
    }
}

/// A leaning pile: canvases stand near-upright facing the room, tops tipped
/// back against the wall, each a step further out.
fn place_leaning_pile(
    pictures: &[Picture],
    first: usize,
    slot: WallSlot,
    base: (f32, f32),
    rng: &mut Rng,
    out: &mut Vec<Placement>,
) {
    // Front (+Z) faces inward.
    let yaw = slot.inward.0.atan2(slot.inward.1);
    for (i, picture) in pictures.iter().enumerate() {
        let height = canvas_dimensions(picture.width, picture.height).y;
        let lean = rng.range(LEAN_MIN, LEAN_MAX);
        let rotation =
            Quat::from_rotation_y(yaw + rng.range(-0.12, 0.12)) * Quat::from_rotation_x(-lean);
        let out_from_wall = WALL_STANDOFF + i as f32 * LEAN_STEP;
        // Slight fan along the wall.
        let along = rng.range(-0.15, 0.15);
        let across = (slot.inward.1 * along, -slot.inward.0 * along);
        out.push(Placement {
            index: first + i,
            position: Vec3::new(
                base.0 + slot.inward.0 * out_from_wall + across.0,
                FLOOR_Y + (height / 2.0) * lean.cos() + 0.02,
                base.1 + slot.inward.1 * out_from_wall + across.1,
            ),
            rotation,
        });
    }
}

/// Starting poses for `pictures`, arranged into disorganised piles.
pub fn pile_placements(pictures: &[Picture], room: Room, rng: &mut Rng) -> Vec<Placement> {
    let mut placements = Vec::with_capacity(pictures.len());
    let mut centres: Vec<(f32, f32)> = Vec::new();
    let mut first = 0;
    for size in pile_sizes(pictures.len(), rng) {
        let pile = &pictures[first..first + size];
        if rng.unit() < LEANING_FRACTION {
            let (slot, base) = pick_wall_slot(room, &centres, rng);
            place_leaning_pile(pile, first, slot, base, rng, &mut placements);
            centres.push((base.0 + slot.inward.0, base.1 + slot.inward.1));
        } else {
            let centre = pick_floor_centre(room, &centres, rng);
            place_flat_stack(pile, first, centre, rng, &mut placements);
            centres.push(centre);
        }
        first += size;
    }
    placements
}

/// The pose a picture added while the room runs drops from: a fresh floor
/// centre, face up, [`DROP_HEIGHT`] above the floor.
pub fn drop_placement(picture: &Picture, room: Room, rng: &mut Rng) -> (Vec3, Quat) {
    let centre = pick_floor_centre(room, &[], rng);
    let depth = canvas_dimensions(picture.width, picture.height).z;
    let rotation = face_up(rng);
    (
        Vec3::new(centre.0, FLOOR_Y + DROP_HEIGHT + depth / 2.0, centre.1),
        rotation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{Level, Space};
    use crate::source::PictureId;

    fn pictures(count: usize) -> Vec<Picture> {
        (0..count)
            .map(|i| Picture {
                id: PictureId::new(&format!("p{i}.png")),
                width: if i % 2 == 0 { 2400 } else { 3000 },
                height: if i % 2 == 0 { 3000 } else { 2400 },
            })
            .collect()
    }

    #[test]
    fn piles_hold_four_to_six_and_fold_stragglers() {
        for seed in 0..200 {
            let mut rng = Rng::new(seed);
            for count in [0, 1, 3, 4, 7, 9, 10, 77, 200] {
                let sizes = pile_sizes(count, &mut rng);
                assert_eq!(sizes.iter().sum::<usize>(), count);
                for (i, size) in sizes.iter().enumerate() {
                    let last = i + 1 == sizes.len();
                    // Only the last pile may be small (when the folder is),
                    // or large (when it took 1–3 stragglers).
                    assert!(*size >= MIN_PILE.min(count), "{sizes:?}");
                    assert!(*size <= MAX_PILE || last, "{sizes:?}");
                    assert!(*size < MAX_PILE + MIN_PILE, "{sizes:?}");
                }
            }
        }
    }

    #[test]
    fn every_canvas_starts_inside_the_spawn_room_above_the_floor() {
        let room = Level::compile().room();
        for seed in 0..50 {
            let mut rng = Rng::new(seed);
            let pics = pictures(77);
            let placements = pile_placements(&pics, room, &mut rng);
            assert_eq!(placements.len(), 77);
            for (i, p) in placements.iter().enumerate() {
                assert_eq!(p.index, i);
                assert!(p.position.is_finite() && p.rotation.is_finite());
                assert!(p.position.x.abs() < room.width / 2.0, "{:?}", p.position);
                assert!(p.position.z.abs() < room.depth / 2.0, "{:?}", p.position);
                assert!(p.position.y > 0.0 && p.position.y < 1.0, "{:?}", p.position);
                assert!((p.rotation.length() - 1.0).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn flat_stacks_lie_face_up_and_leaning_piles_face_the_room() {
        let room = Level::compile().room();
        let mut rng = Rng::new(3);
        let pics = pictures(200);
        let placements = pile_placements(&pics, room, &mut rng);
        let (mut flat, mut leaning) = (0, 0);
        for p in &placements {
            let front = p.rotation * Vec3::Z;
            if front.y > 0.99 {
                flat += 1;
            } else {
                leaning += 1;
                // Tipped back 10–17°, front toward the room centre side.
                let tilt = front.y.asin();
                assert!(
                    (LEAN_MIN - 1e-3..=LEAN_MAX + 1e-3).contains(&tilt),
                    "tilt {tilt}"
                );
                let inward = Vec3::new(-p.position.x, 0.0, -p.position.z);
                assert!(front.dot(inward) > 0.0);
            }
        }
        // Both kinds appear, leaning in the minority.
        assert!(
            flat > leaning && leaning > 20,
            "{flat} flat, {leaning} leaning"
        );
    }

    #[test]
    fn pile_centres_keep_clear_of_the_player_spawn() {
        for space in Space::ALL {
            let room = Level::of(space).room();
            let mut rng = Rng::new(11);
            let mut clear = 0;
            for _ in 0..500 {
                let (x, z) = pick_floor_centre(room, &[], &mut rng);
                clear += usize::from(far_from_player(room, x, z));
                assert!(x.abs() <= room.width / 2.0 - WALL_MARGIN);
                assert!(z.abs() <= room.depth / 2.0 - WALL_MARGIN);
            }
            // With no other piles a clear spot is always found.
            assert_eq!(clear, 500, "{space:?}");
        }
    }

    #[test]
    fn hall_piles_keep_clear_of_the_divider() {
        let room = Level::of(Space::Hall).room();
        assert_eq!(room.keep_out.len(), 2);
        let mut rng = Rng::new(3);
        let placements = pile_placements(&pictures(60), room, &mut rng);
        for p in placements {
            for wall in room.keep_out {
                let ox = (p.position.x - wall.cx).abs() - wall.sx / 2.0;
                let oz = (p.position.z - wall.cz).abs() - wall.sz / 2.0;
                assert!(ox.max(oz) > 0.5, "{p:?} by {wall:?}");
            }
        }
    }

    #[test]
    fn a_live_added_canvas_drops_from_above_the_floor() {
        let room = Level::compile().room();
        let mut rng = Rng::new(5);
        let (position, rotation) = drop_placement(&pictures(1)[0], room, &mut rng);
        assert!((position.y - (DROP_HEIGHT + 0.025)).abs() < 1e-6);
        assert!((rotation * Vec3::Z).y > 0.999);
    }
}
