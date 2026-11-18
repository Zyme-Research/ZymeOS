import * as THREE from 'three';
import { RAPIER } from './physics.js';
import { ROOM } from './level.js';
import { createCanvasMesh, canvasDimensions } from './canvas.js';

// Physics placement for the canvas artworks. Replaces the temporary
// placeCanvasLineup() seam from issue [03]: every canvas becomes a Rapier
// dynamic rigid body with a box collider matching its geometry, spawned as a
// disorganised mess in the spawn room — flat stacks with slight random
// offset/rotation and canvases leaning against the walls — then left for the
// solver to settle on load.
//
// Pile positions are procedurally scattered inside the room (no hand-placed
// per-artwork coordinates): images are chunked into piles of 4–6, each pile is
// dropped at a rejection-sampled location, and physics does the rest.

// --- Physics tuning (chosen to keep stacks stable and settle without jitter or
//     explosion; the Spec leaves these to the executor). ---
const FRICTION = 0.9; // high so stacked/leaning canvases grip and don't slide
const RESTITUTION = 0.0; // no bounce — piles should slump, not scatter
const LINEAR_DAMPING = 0.6; // bleed off velocity quickly on load
const ANGULAR_DAMPING = 1.2; // kill spin so leaning canvases settle, don't tumble
const DENSITY = 40; // ~1–2 kg per canvas — light enough for the player to nudge

// --- Layout tuning ---
const MIN_PILE = 4;
const MAX_PILE = 6;
const FLOOR_Y = 0; // top of the level floor (see level.js)
const WALL_MARGIN = 3.5; // keep pile centres this far from the side walls
const MIN_PILE_DIST = 2.4; // min spacing between pile centres
const PLAYER_SPAWN = { x: 0, z: 8 }; // mirrors Player SPAWN in player.js
const PLAYER_CLEARANCE = 3.0; // don't bury the player in canvases on load
const LEANING_FRACTION = 0.4; // roughly this share of piles lean on a wall

const STACK_GAP = 0.01; // vertical gap between flat-stacked layers
const STACK_JITTER = 0.09; // random x/z offset per flat layer (the "mess")
const WALL_STANDOFF = 0.35; // gap from wall face to the first leaning canvas
const LEAN_STEP = 0.14; // each further leaning canvas steps this far off the wall
const LEAN_MIN = 0.17; // ~10° minimum lean
const LEAN_MAX = 0.30; // ~17° maximum lean

const Y_AXIS = new THREE.Vector3(0, 1, 0);
const X_AXIS = new THREE.Vector3(1, 0, 0);

const rand = (min, max) => min + Math.random() * (max - min);

// Interior wall faces, with the inward normal (toward room centre) and the
// axis canvases spread along. Derived from ROOM so nothing is hand-placed.
function wallSlots() {
  const halfW = ROOM.width / 2;
  const halfD = ROOM.depth / 2;
  return [
    { axis: 'x', face: { x: 0, z: -halfD }, inward: { x: 0, z: 1 }, span: halfW },
    { axis: 'x', face: { x: 0, z: halfD }, inward: { x: 0, z: -1 }, span: halfW },
    { axis: 'z', face: { x: halfW, z: 0 }, inward: { x: -1, z: 0 }, span: halfD },
    { axis: 'z', face: { x: -halfW, z: 0 }, inward: { x: 1, z: 0 }, span: halfD },
  ];
}

function farFromPlayer(x, z) {
  const dx = x - PLAYER_SPAWN.x;
  const dz = z - PLAYER_SPAWN.z;
  return dx * dx + dz * dz >= PLAYER_CLEARANCE * PLAYER_CLEARANCE;
}

function farFromOtherPiles(x, z, centres) {
  return centres.every((c) => {
    const dx = x - c.x;
    const dz = z - c.z;
    return dx * dx + dz * dz >= MIN_PILE_DIST * MIN_PILE_DIST;
  });
}

// Split the images into consecutive piles of 4–6.
function chunkIntoPiles(images) {
  const piles = [];
  let i = 0;
  while (i < images.length) {
    const remaining = images.length - i;
    // Avoid orphaning a tiny final pile: if a full-size pile would leave 1–3
    // stragglers, fold them into this one instead.
    let size = Math.floor(rand(MIN_PILE, MAX_PILE + 1));
    if (remaining - size > 0 && remaining - size < MIN_PILE) size = remaining;
    size = Math.min(size, remaining);
    piles.push(images.slice(i, i + size));
    i += size;
  }
  return piles;
}

// Pick a scattered centre for a floor stack, avoiding walls, the player spawn,
// and existing pile centres. Falls back to the last candidate after a bounded
// number of tries so a crowded room can never hang.
function pickFloorCentre(centres) {
  const halfW = ROOM.width / 2 - WALL_MARGIN;
  const halfD = ROOM.depth / 2 - WALL_MARGIN;
  let candidate = { x: 0, z: 0 };
  for (let attempt = 0; attempt < 40; attempt++) {
    candidate = { x: rand(-halfW, halfW), z: rand(-halfD, halfD) };
    if (
      farFromPlayer(candidate.x, candidate.z) &&
      farFromOtherPiles(candidate.x, candidate.z, centres)
    ) {
      return candidate;
    }
  }
  return candidate;
}

function pickWallSlot(centres) {
  const slots = wallSlots();
  let choice = null;
  for (let attempt = 0; attempt < 40; attempt++) {
    const slot = slots[Math.floor(Math.random() * slots.length)];
    const along = rand(-(slot.span - WALL_MARGIN), slot.span - WALL_MARGIN);
    const base =
      slot.axis === 'x'
        ? { x: along, z: slot.face.z }
        : { x: slot.face.x, z: along };
    const centre = {
      x: base.x + slot.inward.x * 1.0,
      z: base.z + slot.inward.z * 1.0,
    };
    choice = { slot, base };
    if (
      farFromPlayer(centre.x, centre.z) &&
      farFromOtherPiles(centre.x, centre.z, centres)
    ) {
      return choice;
    }
  }
  return choice;
}

// A flat stack: canvases lie face-up on the floor, each layer nudged and spun a
// little so the pile looks tossed rather than neatly squared.
function placeFlatStack(pileImages, centre) {
  const placed = [];
  let stackTop = 0;
  for (const image of pileImages) {
    const { depth } = canvasDimensions(image.width, image.height);
    // Rotate -90° about X so the thin (depth) axis points up and the image
    // face lies upward; random yaw makes the stack messy.
    const quat = new THREE.Quaternion().setFromEuler(
      new THREE.Euler(-Math.PI / 2, rand(-Math.PI, Math.PI), 0, 'YXZ')
    );
    const position = {
      x: centre.x + rand(-STACK_JITTER, STACK_JITTER),
      y: FLOOR_Y + stackTop + depth / 2 + 0.01,
      z: centre.z + rand(-STACK_JITTER, STACK_JITTER),
    };
    stackTop += depth + STACK_GAP;
    placed.push({ image, position, quat });
  }
  return placed;
}

// A leaning pile: canvases stand near-upright with the image facing into the
// room, tops tipped back against the wall, each one a step further out so they
// rest on the wall and on each other.
function placeLeaningPile(pileImages, slot, base) {
  const placed = [];
  const yaw = Math.atan2(slot.inward.x, slot.inward.z); // front (+Z) faces inward
  pileImages.forEach((image, i) => {
    const { height } = canvasDimensions(image.width, image.height);
    const lean = rand(LEAN_MIN, LEAN_MAX);
    const quat = new THREE.Quaternion().setFromAxisAngle(
      Y_AXIS,
      yaw + rand(-0.12, 0.12)
    );
    // Tip the top toward the wall (negative rotation about the canvas's own X).
    quat.multiply(new THREE.Quaternion().setFromAxisAngle(X_AXIS, -lean));

    const out = WALL_STANDOFF + i * LEAN_STEP;
    const along = rand(-0.15, 0.15); // slight fan along the wall
    const acrossX = slot.inward.z * along; // perpendicular-to-inward, in plane
    const acrossZ = -slot.inward.x * along;
    const position = {
      x: base.x + slot.inward.x * out + acrossX,
      y: FLOOR_Y + (height / 2) * Math.cos(lean) + 0.02,
      z: base.z + slot.inward.z * out + acrossZ,
    };
    placed.push({ image, position, quat });
  });
  return placed;
}

// Create the Rapier dynamic body + matching box collider and the three.js mesh
// for one canvas, wired together for per-frame syncing.
function createCanvasBody(scene, world, { image, position, quat }) {
  const mesh = createCanvasMesh(image);
  const { width, height, depth } = canvasDimensions(image.width, image.height);

  const bodyDesc = RAPIER.RigidBodyDesc.dynamic()
    .setTranslation(position.x, position.y, position.z)
    .setRotation({ x: quat.x, y: quat.y, z: quat.z, w: quat.w })
    .setLinearDamping(LINEAR_DAMPING)
    .setAngularDamping(ANGULAR_DAMPING);
  const body = world.createRigidBody(bodyDesc);

  const colliderDesc = RAPIER.ColliderDesc.cuboid(width / 2, height / 2, depth / 2)
    .setFriction(FRICTION)
    .setRestitution(RESTITUTION)
    .setDensity(DENSITY);
  world.createCollider(colliderDesc, body);

  // Seed the mesh transform so it renders correctly on frame 0, before the
  // first world.step(); the loop keeps it in sync thereafter.
  mesh.position.set(position.x, position.y, position.z);
  mesh.quaternion.copy(quat);
  scene.add(mesh);

  return { mesh, body };
}

/**
 * Spawn every canvas as a physics body arranged into disorganised piles in the
 * spawn room. The returned pairs must be synced each frame after world.step()
 * (see syncPiles) so the meshes follow the settling bodies.
 *
 * @param {THREE.Scene} scene
 * @param {RAPIER.World} world
 * @param {import('./gallery.js').GalleryImage[]} images
 * @returns {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }[]}
 */
export function spawnCanvasPiles(scene, world, images) {
  const piles = chunkIntoPiles(images);
  const centres = [];
  const pairs = [];

  piles.forEach((pileImages, pileIndex) => {
    // Alternate deterministically-ish between leaning and flat so both kinds
    // always appear even with few piles, biased by LEANING_FRACTION.
    const leaning = Math.random() < LEANING_FRACTION;

    let placed;
    if (leaning) {
      const slot = pickWallSlot(centres);
      if (slot) {
        placed = placeLeaningPile(pileImages, slot.slot, slot.base);
        centres.push({
          x: slot.base.x + slot.slot.inward.x,
          z: slot.base.z + slot.slot.inward.z,
        });
      }
    }
    if (!placed) {
      const centre = pickFloorCentre(centres);
      placed = placeFlatStack(pileImages, centre);
      centres.push(centre);
    }

    for (const item of placed) {
      pairs.push(createCanvasBody(scene, world, item));
    }
    void pileIndex;
  });

  return pairs;
}

// Height a live-added canvas is dropped from so it visibly falls into the pile
// rather than popping into existence flat on the floor (issue [11]).
const DROP_HEIGHT = 0.6;

/**
 * Spawn a single freshly-added canvas into the disorganised pile area (issue
 * [11], live folder watching). Reuses the same scattered floor-centre picker and
 * body/mesh factory as the bulk pile spawner, so one added file lands and settles
 * exactly like a canvas from the initial load — just dropped from a small height
 * at a fresh location with a random face-up spin. Returns the mesh↔body pair to
 * register with the grab controller and sync each frame.
 *
 * @param {THREE.Scene} scene
 * @param {RAPIER.World} world
 * @param {import('./gallery.js').GalleryImage} image
 * @returns {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }}
 */
export function spawnCanvasIntoPile(scene, world, image) {
  const centre = pickFloorCentre([]);
  const { depth } = canvasDimensions(image.width, image.height);
  // Face-up (thin axis up) with a random yaw, matching a flat-stack canvas.
  const quat = new THREE.Quaternion().setFromEuler(
    new THREE.Euler(-Math.PI / 2, rand(-Math.PI, Math.PI), 0, 'YXZ')
  );
  const position = {
    x: centre.x,
    y: FLOOR_Y + DROP_HEIGHT + depth / 2,
    z: centre.z,
  };
  return createCanvasBody(scene, world, { image, position, quat });
}

// Create a canvas body at an exact saved pose (from persisted state, issue
// [07]) rather than a procedural pile slot. Hung canvases come back Fixed (they
// stay put where they were hung); loose ones come back Dynamic and are given the
// same friction/damping as a pile canvas so a later take-down or nudge behaves
// identically to a freshly-spawned one.
function createRestoredCanvasBody(scene, world, image, entry) {
  const mesh = createCanvasMesh(image);
  const { width, height, depth } = canvasDimensions(image.width, image.height);
  const p = entry.position;
  const r = entry.rotation;
  const hung = !!entry.hung;
  // Persisted resize (issue [10]): a hung canvas remembers its scale. The saved
  // position is already its scaled (flush-to-wall) centre, so only the mesh and
  // collider need rescaling — the pose is restored verbatim.
  const scale = typeof entry.scale === 'number' && entry.scale > 0 ? entry.scale : 1;

  const desc = (hung ? RAPIER.RigidBodyDesc.fixed() : RAPIER.RigidBodyDesc.dynamic())
    .setTranslation(p.x, p.y, p.z)
    .setRotation({ x: r.x, y: r.y, z: r.z, w: r.w })
    .setLinearDamping(LINEAR_DAMPING)
    .setAngularDamping(ANGULAR_DAMPING);
  const body = world.createRigidBody(desc);

  const colliderDesc = RAPIER.ColliderDesc.cuboid(
    (width / 2) * scale,
    (height / 2) * scale,
    (depth / 2) * scale
  )
    .setFriction(FRICTION)
    .setRestitution(RESTITUTION)
    .setDensity(DENSITY);
  world.createCollider(colliderDesc, body);

  mesh.position.set(p.x, p.y, p.z);
  mesh.quaternion.set(r.x, r.y, r.z, r.w);
  mesh.scale.set(scale, scale, scale);
  mesh.userData.scale = scale;
  scene.add(mesh);

  return { mesh, body, hung };
}

/**
 * Reconcile the folder snapshot against the persisted state. Pure — no THREE,
 * Rapier, or DOM — so it is unit-testable headlessly.
 *
 * - filename in snapshot AND in state  → restore exactly (has a saved pose)
 * - filename in snapshot only          → spawn fresh into the disorganised pile
 * - filename in state only             → dropped (its file is gone; nothing spawns)
 *
 * @param {import('./gallery.js').GalleryImage[]} images  The folder snapshot.
 * @param {{ canvases?: Object }} state  The persisted state (may be empty/null).
 * @returns {{ restored: {image: any, entry: any}[], fresh: any[], dropped: string[] }}
 */
export function reconcileState(images, state) {
  const canvases = (state && state.canvases) || {};
  const restored = [];
  const fresh = [];
  const seen = new Set();
  for (const image of images) {
    seen.add(image.filename);
    const entry = canvases[image.filename];
    if (entry && entry.position && entry.rotation) {
      restored.push({ image, entry });
    } else {
      fresh.push(image);
    }
  }
  const dropped = Object.keys(canvases).filter((f) => !seen.has(f));
  return { restored, fresh, dropped };
}

/**
 * Spawn the whole gallery, reconciled against persisted state: images with a
 * saved pose are restored exactly (hung ones Fixed, loose ones Dynamic), and
 * images without one drop into fresh disorganised piles. Entries that exist only
 * in state (their files are gone) spawn nothing and are pruned on the next save.
 *
 * @param {THREE.Scene} scene
 * @param {RAPIER.World} world
 * @param {import('./gallery.js').GalleryImage[]} images  The folder snapshot.
 * @param {{ canvases?: Object }} state  The persisted state (may be empty/null).
 * @returns {{ pairs: {mesh: THREE.Mesh, body: RAPIER.RigidBody}[], hungBodies: RAPIER.RigidBody[], dropped: string[] }}
 */
export function spawnGallery(scene, world, images, state) {
  const { restored, fresh, dropped } = reconcileState(images, state);

  const pairs = [];
  const hungBodies = [];
  for (const { image, entry } of restored) {
    const { mesh, body, hung } = createRestoredCanvasBody(scene, world, image, entry);
    pairs.push({ mesh, body });
    if (hung) hungBodies.push(body);
  }

  // Fresh images fall into procedural piles alongside the restored canvases.
  for (const pair of spawnCanvasPiles(scene, world, fresh)) pairs.push(pair);

  return { pairs, hungBodies, dropped };
}

// Scratch quaternions for interpolated rotation (see syncPiles). Module-level so
// the per-frame loop allocates nothing.
const _prevQ = new THREE.Quaternion();
const _curQ = new THREE.Quaternion();

// --- Interpolation bookkeeping (issue [18], trimmed in issue [28]) ----------
//
// Three fields live on mesh.userData (no side map needed):
//   prevPos / prevQuat — the body's pose one fixed physics step behind its
//                        current pose, i.e. the near end of the interpolation.
//   poseSettled        — the mesh has already been copied from a body that
//                        cannot move again until it is woken, changes body type
//                        or is explicitly teleported. Cleared the moment the
//                        body starts moving again, and by resetPrevPose().
//
// Why the skip matters ([28]): body.translation() and body.rotation() are not
// cheap reads. Each one costs a wasm Box alloc + free, several boundary
// crossings, two JS object allocations and a FinalizationRegistry
// register/unregister pair. With 77 canvases the per-sub-step save plus the
// per-frame sync were ~310 such calls a frame — ~45,000 FinalizationRegistry
// operations a second at 144 Hz, which is a direct driver of minor GCs and the
// 1–3 ms frame spikes they land as. Almost all of those calls asked bodies that
// were asleep on the floor or bolted to a wall where they were an instant ago.

/**
 * True when a body may have moved since we last looked at it. A Dynamic body
 * Rapier has put to sleep is frozen until something wakes it, and a Fixed (hung)
 * body never integrates at all: both only ever change pose through an explicit
 * teleport, and every teleport site calls resetPrevPose() below. bodyType() and
 * isSleeping() return a plain number / boolean across the wasm boundary and
 * allocate nothing, so this is strictly cheaper than the two accessor calls it
 * replaces.
 */
function canMove(body) {
  return body.bodyType() === RAPIER.RigidBodyType.Dynamic && !body.isSleeping();
}

/** Write a pose into the mesh's prev-pose slots, allocating them once. */
function writePrevPose(ud, t, r) {
  if (!ud.prevPos) ud.prevPos = { x: t.x, y: t.y, z: t.z };
  else {
    ud.prevPos.x = t.x;
    ud.prevPos.y = t.y;
    ud.prevPos.z = t.z;
  }
  if (!ud.prevQuat) ud.prevQuat = { x: r.x, y: r.y, z: r.z, w: r.w };
  else {
    ud.prevQuat.x = r.x;
    ud.prevQuat.y = r.y;
    ud.prevQuat.z = r.z;
    ud.prevQuat.w = r.w;
  }
}

/**
 * Snapshot every body's current transform as its "previous" physics state, for
 * render interpolation (issue [18]). Call once per fixed physics sub-step, right
 * *before* world.step(), so that after the last sub-step of a frame each body's
 * stored prev-pose is the pose one step behind its current pose. syncPiles then
 * renders the mesh at a point between the two, so motion stays smooth even when
 * the render rate and the fixed physics rate differ. The prev-pose is stashed on
 * mesh.userData (not the body) so no extra bookkeeping map is needed.
 *
 * Immobile bodies are skipped ([28]). Skipping is safe because syncPiles leaves
 * every immobile body with prevPos == its current pose, so a body that is woken
 * (or teleported, or flipped back to Dynamic) mid-step still interpolates from
 * exactly where its mesh is standing rather than from a stale pose.
 * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }[]} pairs
 */
export function savePilePrevStates(pairs) {
  for (const { mesh, body } of pairs) {
    if (!canMove(body)) continue;
    writePrevPose(mesh.userData, body.translation(), body.rotation());
  }
}

/**
 * Copy each settling body's transform onto its mesh. Call once per frame, after
 * the physics sub-steps have run. With `alpha` in [0, 1) the mesh is rendered at
 * an interpolated pose between the body's previous physics state (captured by
 * savePilePrevStates) and its current one — this is the render-interpolation half
 * of the fixed-timestep scheme (issue [18]) that keeps motion smooth at any
 * refresh rate. `alpha = 1` (the default) renders the current pose verbatim.
 * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }[]} pairs
 * @param {number} [alpha=1]  Interpolation factor between prev and current pose.
 */
export function syncPiles(pairs, alpha = 1) {
  for (const { mesh, body } of pairs) {
    const ud = mesh.userData;
    const moving = canMove(body);
    // Asleep or hung, and its mesh is already sitting on that exact pose —
    // nothing to read, nothing to write ([28]).
    if (!moving && ud.poseSettled) continue;

    const t = body.translation();
    const r = body.rotation();

    if (!moving) {
      // First frame at rest (it just fell asleep, was hung, or has only now
      // been synced for the first time). Copy the pose *verbatim* rather than
      // interpolated: the body will not move again, so its current pose is the
      // final one and any alpha < 1 would freeze the mesh a fraction of a step
      // short of it. Making prev match keeps the skip above honest.
      mesh.position.set(t.x, t.y, t.z);
      mesh.quaternion.set(r.x, r.y, r.z, r.w);
      writePrevPose(ud, t, r);
      ud.poseSettled = true;
      continue;
    }
    ud.poseSettled = false;

    if (alpha >= 1 || !ud.prevPos) {
      mesh.position.set(t.x, t.y, t.z);
      mesh.quaternion.set(r.x, r.y, r.z, r.w);
      continue;
    }
    const p = ud.prevPos;
    const q = ud.prevQuat;
    mesh.position.set(
      p.x + (t.x - p.x) * alpha,
      p.y + (t.y - p.y) * alpha,
      p.z + (t.z - p.z) * alpha
    );
    _prevQ.set(q.x, q.y, q.z, q.w);
    _curQ.set(r.x, r.y, r.z, r.w);
    _prevQ.slerp(_curQ, alpha);
    mesh.quaternion.copy(_prevQ);
  }
}

/**
 * Snap a canvas's interpolation state to its body's current pose, for use at
 * every site that *teleports* a body with setTranslation/setRotation from an
 * input handler — i.e. between frames, outside the sub-step loop (issue [28]).
 *
 * Without this the mesh still holds the pre-teleport prev-pose, so the next
 * syncPiles lerps it from wherever the canvas used to be to where it now is: a
 * one-frame smear across the room on every hang, take-down and scroll-resize
 * notch. It also matters for the Fixed→Dynamic transition on take-down, where
 * the prev-pose can be arbitrarily old (the body has been skipped as immobile
 * for as long as it hung, or was restored from disk and never saved one at all).
 *
 * Safe to call with a missing pair (headless tests, bodies with no mesh).
 * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody } | null | undefined} pair
 */
export function resetPrevPose(pair) {
  if (!pair || !pair.mesh || !pair.body) return;
  const { mesh, body } = pair;
  const t = body.translation();
  const r = body.rotation();
  writePrevPose(mesh.userData, t, r);
  mesh.position.set(t.x, t.y, t.z);
  mesh.quaternion.set(r.x, r.y, r.z, r.w);
  // Force one more sync pass: cheap (a single frame), and it keeps the settled
  // flag's meaning — "already copied from a body in its final pose" — true even
  // if a later teleport lands while the flag is set.
  mesh.userData.poseSettled = false;
}
