import * as THREE from 'three';
import { createCanvasWeaveTexture } from './textures.js';

// Turns each ingested image into a physical-looking artwork: a shallow box
// (a stretched canvas) with the image on its front face and plain white canvas
// material on every other face.
//
// Sizing is derived from the real pixel dimensions carried by each GalleryImage
// (see gallery.js): the longest edge of the artwork is normalised to a fixed
// world size so a wide photo and a tall one hang at a comparable scale, and the
// aspect ratio is preserved exactly. Depth is a small fraction of that edge so
// the slab looks like a real canvas on stretcher bars.

// Longest edge of any canvas, in metres. A ~1m artwork reads at human scale in
// the 6m-tall room from issue [01].
const LONGEST_EDGE = 1.0;
// Depth as a fraction of the longest edge — thin, like a stretched canvas.
const DEPTH_RATIO = 1 / 20;

// BoxGeometry emits its six faces as material groups in a fixed order:
// [ +X, -X, +Y, -Y, +Z, -Z ]. The image lives on +Z (the "front"); everything
// else is white canvas.
const FRONT_FACE = 4;
// Indices per box face (two triangles), and the resulting group layout after
// mergeCanvasGroups() below reorders them: five white faces, then the front.
const INDICES_PER_FACE = 6;
const WHITE_INDEX_COUNT = 5 * INDICES_PER_FACE;
// Material slots on the merged geometry.
const WHITE_MATERIAL_INDEX = 0;
const FRONT_MATERIAL_INDEX = 1;

// One shared weave texture for the white faces — every canvas can reuse it.
let sharedWeaveTexture = null;
function getWeaveTexture() {
  if (!sharedWeaveTexture) {
    sharedWeaveTexture = createCanvasWeaveTexture();
  }
  return sharedWeaveTexture;
}

/**
 * Compute the artwork's world width/height from its pixel dimensions, keeping
 * the aspect ratio and normalising the longest edge to LONGEST_EDGE.
 * @param {number} pixelWidth
 * @param {number} pixelHeight
 * @returns {{ width: number, height: number, depth: number }}
 */
export function canvasDimensions(pixelWidth, pixelHeight) {
  const aspect = pixelWidth / pixelHeight;
  let width;
  let height;
  if (aspect >= 1) {
    width = LONGEST_EDGE;
    height = LONGEST_EDGE / aspect;
  } else {
    height = LONGEST_EDGE;
    width = LONGEST_EDGE * aspect;
  }
  const depth = LONGEST_EDGE * DEPTH_RATIO;
  return { width, height, depth };
}

/**
 * Build one canvas mesh for a loaded gallery image.
 * @param {import('./gallery.js').GalleryImage} image
 * @returns {THREE.Mesh} A box mesh; `mesh.name` / `mesh.userData.filename`
 *   carry the image's identity.
 */
export function createCanvasMesh(image) {
  const { texture, filename, url, width: pxW, height: pxH } = image;
  const { width, height, depth } = canvasDimensions(pxW, pxH);

  const geometry = new THREE.BoxGeometry(width, height, depth);
  mergeCanvasGroups(geometry);

  // Unlit everywhere (the level has no light rig — see level.js).
  const white = new THREE.MeshBasicMaterial({ map: getWeaveTexture() });
  // The front starts on the always-resident THUMB texture; the LOD manager
  // (src/lod.js) swaps in a higher-res FULL texture when this canvas is among
  // the nearest few, and swaps back when it moves away (issue [12]).
  const front = new THREE.MeshBasicMaterial({ map: texture });

  // Two materials: the five white faces, then the artwork on +Z.
  const materials = [];
  materials[WHITE_MATERIAL_INDEX] = white;
  materials[FRONT_MATERIAL_INDEX] = front;

  const mesh = new THREE.Mesh(geometry, materials);
  mesh.name = filename;
  mesh.userData.filename = filename;
  // Where the raw bytes live, so the LOD manager can stream the FULL tier.
  mesh.userData.url = url;
  // The front-face material, so the LOD manager can swap its map without
  // re-deriving the material layout.
  mesh.userData.frontMaterial = front;
  // This canvas's own tier textures, so they can be disposed when the canvas is
  // removed (issue [11], live folder watching). `thumbTexture` is set now;
  // `fullTexture` is filled in by the LOD manager while streamed and cleared
  // when disposed. The white weave map is shared across every canvas and must
  // NOT be disposed with any single one.
  mesh.userData.thumbTexture = texture;
  mesh.userData.fullTexture = null;
  return mesh;
}

/**
 * Collapse a BoxGeometry's six material groups into two ([27]).
 *
 * three.js pushes one render item — one draw call — per geometry group, and it
 * does NOT coalesce adjacent groups that resolve to the same material instance.
 * A canvas is six groups but only two distinct materials (five faces share one
 * white material instance), so every artwork cost 6 draw calls instead of 2. At
 * ~77 canvases that was 462 of the scene's ~642 calls: by far the single largest
 * item in the frame, all of it bookkeeping for geometry that is already
 * contiguous in one index buffer.
 *
 * The five white faces are not contiguous (+Z sits fourth of six), so the index
 * buffer is reordered — the front face's six indices are moved to the end —
 * and two groups are declared over the result. Reordering indices is free and
 * changes nothing about the mesh: vertices, UVs, normals, `geometry.parameters`
 * (grab.js reads it for the ghost's dimensions) and raycast results are all
 * unaffected.
 * @param {THREE.BoxGeometry} geometry  a 1×1×1-segment box, still ungrouped-by-us
 */
function mergeCanvasGroups(geometry) {
  const index = geometry.index;
  const src = index.array;
  const frontStart = FRONT_FACE * INDICES_PER_FACE;
  const front = src.slice(frontStart, frontStart + INDICES_PER_FACE);
  // White faces in their original order, front face appended last.
  const reordered = new src.constructor(src.length);
  reordered.set(src.subarray(0, frontStart), 0);
  reordered.set(src.subarray(frontStart + INDICES_PER_FACE), frontStart);
  reordered.set(front, WHITE_INDEX_COUNT);
  src.set(reordered);
  index.needsUpdate = true;

  geometry.clearGroups();
  geometry.addGroup(0, WHITE_INDEX_COUNT, WHITE_MATERIAL_INDEX);
  geometry.addGroup(WHITE_INDEX_COUNT, INDICES_PER_FACE, FRONT_MATERIAL_INDEX);
}

// Placement lives in a separate, swappable seam. Issue [03] stood the canvases
// in a temporary floor line-up here; issue [04] replaced that with the physics
// pile spawner in piles.js (spawnCanvasPiles). createCanvasMesh stays
// placement-free so the two concerns never entangle.
