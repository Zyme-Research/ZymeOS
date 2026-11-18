import * as THREE from 'three';

// Procedural (canvas-drawn) placeholder textures. Kept in-repo-free so there
// are no binary assets to manage; every texture is generated at load time.

function makeCanvas(size) {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  return canvas;
}

/**
 * A grid texture: solid base with regular ruled lines. With no light rig the
 * ruled lines are the only depth cue, so this carries both the dark floor (the
 * default base/line) and the light gallery walls (passed a lighter base/line) —
 * the lines read distance, motion and corners as you walk.
 */
export function createGridTexture({
  size = 512,
  base = '#2b2f38',
  line = '#5b6472',
  divisions = 8,
} = {}) {
  const canvas = makeCanvas(size);
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = base;
  ctx.fillRect(0, 0, size, size);

  const step = size / divisions;
  ctx.strokeStyle = line;
  ctx.lineWidth = Math.max(2, size / 256);
  for (let i = 0; i <= divisions; i++) {
    const p = Math.round(i * step) + 0.5;
    ctx.beginPath();
    ctx.moveTo(p, 0);
    ctx.lineTo(p, size);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(0, p);
    ctx.lineTo(size, p);
    ctx.stroke();
  }

  return canvasToTexture(canvas);
}

/**
 * A two-tone checkerboard. Used for walls so orientation and corners read
 * clearly against the ruled floor.
 */
export function createCheckerTexture({
  size = 512,
  colorA = '#3a4048',
  colorB = '#4c545f',
  divisions = 8,
} = {}) {
  const canvas = makeCanvas(size);
  const ctx = canvas.getContext('2d');
  const step = size / divisions;
  for (let y = 0; y < divisions; y++) {
    for (let x = 0; x < divisions; x++) {
      ctx.fillStyle = (x + y) % 2 === 0 ? colorA : colorB;
      ctx.fillRect(x * step, y * step, step, step);
    }
  }
  return canvasToTexture(canvas);
}

/**
 * A subtle off-white canvas-weave: the sides and back of a stretched-canvas
 * artwork. A near-white base with a faint woven cross-hatch so the slab reads as
 * fabric rather than flat plastic under the unlit materials.
 */
export function createCanvasWeaveTexture({
  size = 256,
  base = '#f2efe9',
  thread = 'rgba(0, 0, 0, 0.05)',
  divisions = 32,
} = {}) {
  const canvas = makeCanvas(size);
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = base;
  ctx.fillRect(0, 0, size, size);

  const step = size / divisions;
  ctx.strokeStyle = thread;
  ctx.lineWidth = Math.max(1, step * 0.4);
  for (let i = 0; i < divisions; i++) {
    const p = Math.round(i * step) + 0.5;
    ctx.beginPath();
    ctx.moveTo(p, 0);
    ctx.lineTo(p, size);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(0, p);
    ctx.lineTo(size, p);
    ctx.stroke();
  }

  return canvasToTexture(canvas);
}

function canvasToTexture(canvas) {
  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 4;
  return texture;
}

// -----------------------------------------------------------------------------
// PBR material maps (issue [14]).
//
// The level moved from unlit MeshBasicMaterial to lit MeshStandardMaterial, so
// the floor/wall surfaces now carry real photo-scanned map sets (AmbientCG). The
// jpgs are served from public/textures/ (see .gitignore — the raw downloads stay
// out of git); these helpers load them with the right colour space, wrapping and
// anisotropy and assemble the two level materials.
//
// Tiling is NOT set here: level.js bakes the metres-per-repeat scale straight
// into each box's UVs (applyBoxUV), so every map stays at repeat (1,1) and one
// shared material tiles correctly across boxes of any size.
//
// Map resolution ([27]). The AmbientCG downloads are 2048²; the committed copies
// under public/textures/ are downscaled to 1024². Seven 2048² maps decode to
// ~150 MB of VRAM once mipmapped, and — more to the point than the memory — a
// working set that size thrashes the texture cache, which is what the four-map
// floor was doing at grazing angles. At 1024² the same seven maps are ~37 MB and
// the tiling (2 m per repeat on the floor, 4 m on the walls) still resolves far
// finer than the screen does at any distance you can stand from a surface.
// -----------------------------------------------------------------------------

const TEXTURE_ROOT = '/textures';
const textureLoader = new THREE.TextureLoader();

// Anisotropy. The floor used to ask for 8 because it is the surface seen at the
// most grazing angles — which is exactly why it was expensive ([27]): grazing is
// the case where the hardware actually takes the full sample count, the floor
// fills the lower half of the screen, and the material carries four maps, so 8×
// meant up to 32 texel fetches per fragment down there. Both surfaces now sit at
// the codebase's baseline of 4 (gallery.js, the canvas-weave texture above),
// which the 1024² maps below are comfortably crisp enough for.
const FLOOR_ANISOTROPY = 4;
const WALL_ANISOTROPY = 4;

function loadMap(url, { srgb, anisotropy }) {
  const texture = textureLoader.load(url, undefined, undefined, (err) =>
    console.warn(`[textures] failed to load ${url}:`, err?.message ?? err)
  );
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  // Colour maps are sRGB-encoded; normal/roughness/AO are linear data maps.
  texture.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  texture.anisotropy = anisotropy;
  return texture;
}

/**
 * Wood plank floor material (AmbientCG Planks034B). MeshStandardMaterial with
 * colour, OpenGL-style normal, roughness and ambient-occlusion maps. `roughness`
 * is left at 1 so the roughness map fully drives it, `metalness` at 0 (wood).
 */
export function createWoodFloorMaterial() {
  const root = `${TEXTURE_ROOT}/Planks034B`;
  return new THREE.MeshStandardMaterial({
    map: loadMap(`${root}/Color.jpg`, { srgb: true, anisotropy: FLOOR_ANISOTROPY }),
    normalMap: loadMap(`${root}/NormalGL.jpg`, { srgb: false, anisotropy: FLOOR_ANISOTROPY }),
    roughnessMap: loadMap(`${root}/Roughness.jpg`, { srgb: false, anisotropy: FLOOR_ANISOTROPY }),
    aoMap: loadMap(`${root}/AmbientOcclusion.jpg`, { srgb: false, anisotropy: FLOOR_ANISOTROPY }),
    roughness: 1,
    metalness: 0,
  });
}

/**
 * Plaster wall material (AmbientCG Plaster002), tuned to read as a white gallery
 * wall with only a whisper of surface variance. Two knobs keep the plaster
 * subordinate to the white base, and they are deliberately INDEPENDENT ([30]):
 *   - `plasterInfluence` — how much of the plaster's colour survives the
 *     pre-blend toward the base white (see createBlendedPlasterColor). This is
 *     what keeps the wall white rather than "plastered", so it stays low.
 *   - `bump` — the normal map's depth. These two were originally the same knob,
 *     which meant keeping the wall white also forced its surface geometrically
 *     flat. They are different concerns: colour influence is how *beige* the wall
 *     is, bump is how much tooth it has. With a raking directional light in the
 *     rig, the bump is what gives an otherwise featureless white wall its grain,
 *     and it can be raised without tinting the wall at all.
 */
export function createPlasterWallMaterial({
  base = '#ebe8e1',
  plasterInfluence = 0.2,
  bump = 0.45,
} = {}) {
  const root = `${TEXTURE_ROOT}/Plaster002`;
  const material = new THREE.MeshStandardMaterial({
    map: createBlendedPlasterColor(`${root}/Color.jpg`, { influence: plasterInfluence, base }),
    normalMap: loadMap(`${root}/NormalGL.jpg`, { srgb: false, anisotropy: WALL_ANISOTROPY }),
    roughnessMap: loadMap(`${root}/Roughness.jpg`, { srgb: false, anisotropy: WALL_ANISOTROPY }),
    roughness: 1,
    metalness: 0,
  });
  material.normalScale.set(bump, bump);
  return material;
}

/**
 * The plaster colour map blended toward a flat white base so its influence is
 * only `influence` (~0.2): the result is `influence` plaster over `1 - influence`
 * white. Returns a CanvasTexture that starts as the solid base (so the wall is
 * already legibly white before the jpg decodes) and updates once the plaster
 * image loads. Kept on-canvas — matching this module's other textures — so no
 * custom shader is needed to mix the map toward white.
 */
export function createBlendedPlasterColor(url, { influence = 0.2, base = '#ebe8e1', size = 1024 } = {}) {
  const canvas = makeCanvas(size);
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = base;
  ctx.fillRect(0, 0, size, size);

  const texture = canvasToTexture(canvas); // sRGB, RepeatWrapping, anisotropy 4

  const img = new Image();
  img.onload = () => {
    ctx.drawImage(img, 0, 0, size, size); // full-strength plaster
    ctx.globalAlpha = 1 - influence; // paint the white base back over most of it
    ctx.fillStyle = base;
    ctx.fillRect(0, 0, size, size);
    ctx.globalAlpha = 1;
    texture.needsUpdate = true;
  };
  img.onerror = () => console.warn(`[textures] failed to load plaster colour ${url}`);
  img.src = url;

  return texture;
}
