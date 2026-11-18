// Small scene-graph helpers shared by the level builder and the light rig.
// Kept in its own module so level.js and lighting.js can both use them without
// importing each other (level.js already depends on lighting.js).

/**
 * Freeze a permanently-static object's transform ([27]).
 *
 * `Object3D.updateMatrix()` has no early-out: it unconditionally recomposes the
 * local matrix from position/quaternion/scale AND sets `matrixWorldNeedsUpdate`,
 * so every auto-updating object in the scene pays a matrix compose plus a
 * matrixWorld multiply on every single frame, forever — even though the level
 * geometry, the ceiling panels and the fill lights never move after they are
 * placed. Composing once by hand and turning the auto-update off costs nothing
 * per frame thereafter.
 *
 * Call this AFTER the object is in its final pose.
 * @template {import('three').Object3D} T
 * @param {T} object
 * @returns {T} the same object, for chaining
 */
export function markStatic(object) {
  object.updateMatrix(); // one manual compose; also flags matrixWorld for one update
  object.matrixAutoUpdate = false;
  return object;
}
