import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { RAPIER } from './physics.js';
import { compileLevel, ROOM } from './levelData.js';
import { createWoodFloorMaterial, createPlasterWallMaterial } from './textures.js';
import { buildLighting } from './lighting.js';
import { markStatic } from './sceneUtils.js';

// Labyrinthine gallery level ([09]). The layout is defined as a data-driven grid
// of typed box chunks in levelData.js (which a future level editor would emit);
// this module is the renderer/collider builder — it turns each primitive chunk
// into a mesh and a matching static Rapier collider. Nothing here is hand-placed:
// it just walks the compiled chunk array.
//
// Lit materials ([14]). The level moved from unlit MeshBasicMaterial to
// MeshStandardMaterial carrying real photo-scanned PBR maps: warm wood planks on
// every floor, near-white plaster on every wall and the ceiling. A single crude,
// bright ambient light (see below) keeps everything legible — this is the
// foundation the later lighting-experiment issues build the real rig on. Every
// wall face is still a vertical box side, so [06]'s wall-hang detector accepts
// them all without any change.

// Re-exported for piles.js ([04]) — the spawn-room interior bounds it scatters
// piles within. ROOM is derived from the spawn-room cells in levelData.js and is
// still a rectangle centred on the origin, so pile logic is untouched.
export { ROOM };

// Metres of world covered by one texture repeat, baked into each box's UVs.
// Floor: one Planks034B repeat spans ~13 planks, so a 2m repeat lands each plank
// at ~15cm — real-world plank width at player scale. Walls/ceiling: the plaster
// is pre-blended ~80% to white, so a wider 4m repeat keeps the faint variance
// from reading as an obvious tile.
const FLOOR_TILE = 2;
const WALL_TILE = 4;

/**
 * Builds every level mesh and its static collider from the compiled chunk data,
 * plus the light rig. The rig is entirely static ([29]), so nothing is returned
 * and there is nothing to drive per frame.
 * @param {THREE.Scene} scene
 * @param {RAPIER.World} world
 */
export function buildLevel(scene, world) {
  buildLighting(scene);

  const chunks = compileLevel();
  // Two shared lit materials for the whole level — wood underfoot, plaster on
  // every vertical/overhead surface. UV tiling is baked per-geometry (see
  // applyBoxUV), so one material tiles correctly across boxes of any size — no
  // per-chunk material clones (which would blow up GPU memory across hundreds of
  // boxes).
  const floorMaterial = createWoodFloorMaterial();
  const wallMaterial = createPlasterWallMaterial();

  // Batched static geometry ([27]). The level used to be one Mesh per chunk —
  // 131 draw calls to draw ~1,600 triangles that only ever use two materials,
  // with 131 per-frame matrix recompositions on top. The chunks never move, so
  // their geometries are baked into world space and merged into ONE
  // BufferGeometry per material: 2 draw calls for the whole building.
  //
  // This is a RENDERING-ONLY change. The Rapier colliders below stay exactly as
  // they were — one static cuboid per chunk — so collision, the wall-hang
  // raycast ([06]) and the player capsule see an unchanged world. Merging
  // colliders would fuse separate walls into one convex body and is not done.
  const floorGeos = [];
  const wallGeos = [];

  for (const ch of chunks) {
    const isFloor = ch.type === 'floor' || ch.type === 'platform' || ch.type === 'step';
    const tile = isFloor ? FLOOR_TILE : WALL_TILE;

    const geo = new THREE.BoxGeometry(ch.sx, ch.sy, ch.sz);
    applyBoxUV(geo, ch.sx, ch.sy, ch.sz, tile);
    // Bake the chunk's placement into the vertices; the merged mesh itself sits
    // at the origin.
    geo.translate(ch.cx, ch.cy, ch.cz);
    (isFloor ? floorGeos : wallGeos).push(geo);

    addBoxCollider(world, ch.sx, ch.sy, ch.sz, ch.cx, ch.cy, ch.cz);
  }

  addBatch(scene, floorGeos, floorMaterial, 'level-floor');
  addBatch(scene, wallGeos, wallMaterial, 'level-walls');
}

// Merge one material's worth of baked chunk geometry into a single static mesh.
// The source geometries are disposed after the merge (they never reached the
// GPU — the merged copy is what gets uploaded).
function addBatch(scene, geometries, material, name) {
  if (geometries.length === 0) return null;
  const merged = mergeGeometries(geometries, false);
  for (const g of geometries) g.dispose();
  const mesh = new THREE.Mesh(merged, material);
  mesh.name = name;
  markStatic(mesh);
  scene.add(mesh);
  return mesh;
}

// Rescale a BoxGeometry's UVs so a single RepeatWrapping texture tiles at `tile`
// metres on every face, regardless of the box's size. BoxGeometry emits faces in
// the order +X,−X,+Y,−Y,+Z,−Z (4 verts each); each face's two UV axes map to the
// two box dimensions in its plane. A second UV set (`uv1`) is copied from the
// first because MeshStandardMaterial's aoMap (the wood floor uses one) samples
// uv1, which BoxGeometry does not emit on its own.
function applyBoxUV(geo, sx, sy, sz, tile) {
  const uv = geo.attributes.uv;
  const faceDims = [
    [sz, sy], // +X
    [sz, sy], // −X
    [sx, sz], // +Y
    [sx, sz], // −Y
    [sx, sy], // +Z
    [sx, sy], // −Z
  ];
  for (let f = 0; f < 6; f++) {
    const us = faceDims[f][0] / tile;
    const vs = faceDims[f][1] / tile;
    for (let k = 0; k < 4; k++) {
      const idx = f * 4 + k;
      uv.setXY(idx, uv.getX(idx) * us, uv.getY(idx) * vs);
    }
  }
  uv.needsUpdate = true;
  geo.setAttribute('uv1', uv); // aoMap reads uv1; share the same tiled coords
}

function addBoxCollider(world, sizeX, sizeY, sizeZ, x, y, z) {
  const bodyDesc = RAPIER.RigidBodyDesc.fixed().setTranslation(x, y, z);
  const body = world.createRigidBody(bodyDesc);
  const colliderDesc = RAPIER.ColliderDesc.cuboid(sizeX / 2, sizeY / 2, sizeZ / 2);
  world.createCollider(colliderDesc, body);
}
