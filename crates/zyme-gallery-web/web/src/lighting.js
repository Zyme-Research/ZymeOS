import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { walkableCells, cellToWorld, WALL_HEIGHT, GRID } from './levelData.js';
import { markStatic } from './sceneUtils.js';

// -----------------------------------------------------------------------------
// Lighting — flat bright fill + a coffered luminous ceiling ([29]).
//
// The pooled SpotLight rig is gone. Candidate B ([16], polished in [23]) lit the
// room with a handful of real lights streamed onto the ceiling fixtures nearest
// the player. It worked, but it was a permanent compromise: the pool has to be
// small because zero-intensity lights are NOT free (WebGLLights counts every
// SpotLight regardless of intensity, `#pragma unroll_loop` bakes the count into
// the fragment shader, and a full BRDF_GGX runs per light per fragment), and a
// small pool has to fade lights in and out as you move. The fade is invisible
// per-light but it means the room is only ever lit near the player, so the walls
// away from you sit at the fill level — which is what made them read dark.
//
// A gallery wants flat, bright, functional light and legible artwork more than it
// wants moving pools. So: no real-time lights at all beyond a hemisphere and an
// ambient, tuned so a wall renders at essentially its own albedo, and the
// coffered panels kept as the visible source. This is both the brighter look and
// the cheaper one — NUM_SPOT_LIGHTS drops to 0, so the standard-material shader
// loses its entire per-fragment light loop, and nothing needs a per-frame update.
//
// Tuning note. Three's physical shading divides by π (BRDF_Lambert), so a surface
// renders at its albedo when the irradiance reaching it is π. The constants below
// put a *wall* (normal.y = 0, so it takes the 50/50 hemisphere mix) at ≈3.3,
// which lands the #ebe8e1 plaster near RGB(240, 235, 226) — bright white with a
// whisper of warmth, rather than the ≈RGB(185, 178, 163) grey the old fill gave.
// The floor faces the sky term and so sits a little brighter, the ceiling faces
// the ground term and a little darker, which keeps a hint of vertical shape.
// -----------------------------------------------------------------------------

// Fill tint: near-white, faintly warm. It is deliberately much closer to white
// than the old 0xfff8eb — the plaster's own #ebe8e1 base already carries the
// warmth, and tinting the light on top of it is what pushed the walls to cream.
const FILL = 0xfffdf8;

// Hemisphere ground term — the bounce back off the wood floor. The old rig used
// a near-black 0x2b2620 here, which is the main reason the walls were dark: a
// vertical surface takes the halfway mix between sky and ground, so a black
// ground halved the wall's fill. A light warm bounce is both brighter and a
// better model of what a pale wooden floor actually does.
const GROUND_BOUNCE = 0xd9d2c8;

// Fill intensities. Deliberately reduced from the flat-fill tuning ([29]) by the
// amount the directional below adds back, so a wall the sun does NOT face still
// sits bright — the point of the directional is to lift the walls it does face,
// never to darken the others.
const HEMI_INTENSITY = 1.55;
const AMBIENT_INTENSITY = 1.43;

// One soft directional ([30]). Pure ambient + hemisphere is flat by construction:
// ambient ignores the normal entirely and hemisphere only responds to normal.y,
// so on a *vertical* wall neither one can react to the plaster normal map, and
// every wall in the room shades identically regardless of which way it faces.
// A single directional fixes both at once — walls facing it read brighter than
// walls that don't (form at room scale), and because it arrives at a slant rather
// than straight down it rakes across the plaster and the plank grain, which is
// what actually makes a normal map visible (surface texture reads from grazing
// light, not from overhead).
//
// Aimed down from a corner so its direction has a large horizontal component:
// straight down would give vertical walls dotNL = 0 and change nothing about
// them. At this angle the +X walls take ≈0.55 of it, +Z walls ≈0.45, the floor
// ≈0.70, and the walls facing away take none and simply stay at the fill level.
// No shadow map: shadows across a level this size are not free, and without them
// the light still only ever *adds*, so it cannot introduce a dark corner.
const SUN_COLOR = 0xfffaf0;
const SUN_INTENSITY = 1.4;
const SUN_POSITION = { x: 11, y: 14, z: 9 };

// Coffered ceiling panels (kept from [23], adopted originally from candidate C).
// Unlit and near-white so they stay the brightest surface in the room and still
// read as the light source now that the fill sits much higher. PANEL_INSET is the
// total margin per axis, so the panel is (GRID − PANEL_INSET) square inside its
// 4 m cell and a plaster rib shows between neighbours; PANEL_DROP hangs it just
// below the ceiling slab's bottom face so it never z-fights the plaster.
const PANEL_COLOR = 0xfffdf5;
const PANEL_INSET = 0.7;
const PANEL_DROP = 0.03;
const PANEL_Y = WALL_HEIGHT - PANEL_DROP;

/**
 * Build the gallery's lighting. Everything here is static — placed once, frozen,
 * and never updated again — so there is nothing to drive per frame.
 * @param {THREE.Scene} scene
 */
export function buildLighting(scene) {
  // --- Fill ----------------------------------------------------------------
  // Both lights are placed once and never move, so freeze their transforms and
  // stop them recomposing a matrix every frame ([27]).
  const hemi = new THREE.HemisphereLight(FILL, GROUND_BOUNCE, HEMI_INTENSITY);
  hemi.position.set(0, WALL_HEIGHT, 0);
  scene.add(markStatic(hemi));
  scene.add(markStatic(new THREE.AmbientLight(FILL, AMBIENT_INTENSITY)));

  // The raking directional. Its target stays at the default origin, so the
  // direction is simply the position — see SUN_POSITION for the angle rationale.
  const sun = new THREE.DirectionalLight(SUN_COLOR, SUN_INTENSITY);
  sun.position.set(SUN_POSITION.x, SUN_POSITION.y, SUN_POSITION.z);
  sun.castShadow = false;
  scene.add(markStatic(sun));

  // --- Coffered luminous panels --------------------------------------------
  // One panel per walkable cell, pulled straight from the level data so they land
  // in rows down every corridor and across every room with no hand placement.
  // They are identical, unlit and permanently static, so they bake into ONE
  // merged geometry: a single draw call and nothing to update per frame ([27]).
  // DoubleSide so the glow shows however the panel is viewed; the level's ceiling
  // slab stays above them as the physical lit surface, and its plaster shows
  // through the inset gap as the coffer ribs.
  const panelGeos = [];
  for (const { col, row } of walkableCells()) {
    const { x, z } = cellToWorld(col, row);
    const geo = new THREE.PlaneGeometry(GRID - PANEL_INSET, GRID - PANEL_INSET);
    geo.rotateX(Math.PI / 2); // face down, toward the room
    geo.translate(x, PANEL_Y, z);
    panelGeos.push(geo);
  }
  if (panelGeos.length === 0) return;

  const merged = mergeGeometries(panelGeos, false);
  for (const g of panelGeos) g.dispose();
  const panels = new THREE.Mesh(
    merged,
    new THREE.MeshBasicMaterial({ color: PANEL_COLOR, side: THREE.DoubleSide })
  );
  panels.name = 'ceiling-panels';
  scene.add(markStatic(panels));
}
