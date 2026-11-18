import RAPIER from '@dimforge/rapier3d-compat';

// Single shared Rapier world. Everything (level colliders, the player capsule,
// and anything added by later features) lives in this one world so physics is
// consistent across the whole game.

export const GRAVITY = { x: 0, y: -20, z: 0 };

let rapierReady = null;

/** Loads the Rapier wasm bundle once. Safe to await repeatedly. */
export function initRapier() {
  if (!rapierReady) {
    rapierReady = RAPIER.init().then(() => RAPIER);
  }
  return rapierReady;
}

/** Creates the one physics world used by the whole game. */
export function createWorld() {
  return new RAPIER.World(GRAVITY);
}

export { RAPIER };
