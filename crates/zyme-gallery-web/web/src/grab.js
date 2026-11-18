import * as THREE from 'three';
import { RAPIER } from './physics.js';
import { resetPrevPose } from './piles.js';

// The core interaction verb: grab-and-carry *and* wall hanging, driven by one
// state machine over a single input (left-click while pointer-locked).
//
// - IDLE, crosshair on a carriable canvas within reach → click grabs it.
// - CARRYING → a centre-screen velocity spring keeps the (still live, still
//   colliding) dynamic body 1.5 m in front of the camera. If the crosshair also
//   sees a wall within ~2.5 m the controller enters *placement mode*: a subtle
//   ghost previews where the artwork would land, aligned to the wall normal at
//   the hit height. A click then either HANGS it (in placement mode) or drops it.
// - HANGING makes the rigid body Fixed and snaps it flush to the wall (back face
//   a hair off the surface, front facing out along the wall normal).
// - IDLE, crosshair on a hung canvas within reach → click takes it down: the
//   body goes Dynamic again and passes straight back into the carried state.
//
// One concern per module: this owns the whole grab→carry→hang→take-down verb as
// a single state machine, because a single click has to resolve against combined
// state (am I carrying? is a wall in front of me? is the thing under the
// crosshair hung?) — splitting that across two modules would just make them call
// each other. It owns nothing about spawning or rendering; it is handed the
// mesh↔body pairs from piles.js (setPairs) and the scene (for the ghost mesh),
// and it drives velocities/positions that main.js's world.step()/syncPiles loop
// turns into motion. Hung bodies stay in `pairs`, so syncPiles keeps their
// meshes glued to their (now Fixed) bodies with no extra bookkeeping.

// --- Carry tuning (unchanged from issue [05]). ---
const PICKUP_RANGE = 3.0; // m — clicking a canvas within this range picks it up
const HOLD_DISTANCE = 1.5; // m — the carry point in front of the camera

const FOLLOW_STIFFNESS = 12; // 1/s — higher is snappier, lower swings more
const MAX_FOLLOW_SPEED = 12; // m/s — cap so a large gap can't launch the body
const ORIENT_STIFFNESS = 10; // 1/s
const MAX_ANGULAR_SPEED = 12; // rad/s
const WEDGE_DISTANCE = 1.4; // m the body may trail the target before it counts
const WEDGE_TIME = 0.6; // s it must stay wedged before we let go

// --- Hang tuning (the Spec leaves these to the executor). ---
const PLACEMENT_RANGE = 2.5; // m — enter placement mode when a wall is this close
// A surface counts as a hangable *wall* only if its normal is near-horizontal.
// Floors/ceilings have a near-vertical normal (|y|≈1) and are rejected; a true
// wall has |y|≈0. 0.5 (≈60° from horizontal) is a generous margin for any
// plausibly wall-like face while still excluding floors and ceilings.
const WALL_NORMAL_MAX_Y = 0.5;
const WALL_OFFSET = 0.02; // m — gap between the canvas back face and the wall
// Size the placement ghost is pre-built at, before any canvas has been picked
// up ([27]). It only has to exist so its shader compiles at startup; the box is
// rebuilt at the held canvas's real dimensions the first time it is shown. These
// match canvas.js's LONGEST_EDGE / DEPTH_RATIO defaults.
const GHOST_DIMS = { width: 1, height: 1, depth: 0.05 };

// --- Resize tuning (issue [10]; the Spec leaves these to the executor). ---
// Continuous scale range applied uniformly to a hung canvas relative to its
// native size, aspect ratio locked (uniform scale preserves it).
const MIN_SCALE = 0.25;
const MAX_SCALE = 4.0;
// Scroll sensitivity. Scaling is multiplicative (exp of the wheel delta) so each
// notch is a constant *ratio* — it feels the same whether the piece is tiny or
// huge, and it can never cross zero. A typical wheel notch is deltaY ≈ ±100, so
// 0.0015 gives ~1.16× per notch (scroll up grows, down shrinks).
const SCALE_SENSITIVITY = 0.0015;

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();
const _toTarget = new THREE.Vector3();
const _qCur = new THREE.Quaternion();
const _qErr = new THREE.Quaternion();
const _axis = new THREE.Vector3();

// Scratch vectors for placement-pose maths.
const _hitPoint = new THREE.Vector3();
const _n = new THREE.Vector3();
const _xAxis = new THREE.Vector3();
const _yAxis = new THREE.Vector3();
const _basis = new THREE.Matrix4();
const _up = new THREE.Vector3(0, 1, 0);

// Scratch for the resize maths (kept separate from the carry scratch above so a
// wheel event mid-frame can never clobber the update() loop's working vectors).
const _scaleQ = new THREE.Quaternion();
const _scaleN = new THREE.Vector3();

// One reused Rapier ray for the centre-screen cast — _castCenterRay runs at
// least once per frame while pointer-locked (HUD hint + carry placement), so
// allocating a fresh Ray plus its two point objects each frame was needless
// churn (perf audit, issue [19]). The cast is synchronous, so mutating this in
// place before each call is safe. Lazily created: RAPIER is only defined after
// the wasm loads, which is guaranteed by the time any cast fires.
let _ray = null;

export class GrabController {
  /**
   * @param {THREE.Camera} camera  The player camera (its world transform is the
   *   reference frame for the pickup ray and the carry point).
   * @param {RAPIER.World} world
   * @param {HTMLElement} domElement  The pointer-lock target; clicks on it while
   *   locked are the interact input.
   * @param {THREE.Scene} [scene]  Where the placement ghost is added. Optional so
   *   the state machine can be driven headlessly in tests without a scene.
   */
  constructor(camera, world, domElement, scene = null) {
    this.camera = camera;
    this.world = world;
    this.dom = domElement;
    this.scene = scene;

    // rigidBody.handle -> { mesh, body }. Populated via setPairs once the
    // canvases have spawned (spawning is async in main.js). Hung canvases stay
    // in here so their meshes keep syncing and so take-down can find them.
    this.grabbable = new Map();

    // { body, dims, savedGravity, savedLinDamp, savedAngDamp } while carrying,
    // else null. `dims` sizes the ghost preview.
    this.held = null;
    this.wedgeTimer = 0;

    // rigidBody.handle -> { body, savedGravity, savedLinDamp, savedAngDamp } for
    // every canvas currently fixed to a wall (so take-down can restore it).
    this.hung = new Map();

    // Cached placement pose from the last update() while carrying, or null when
    // no wall is in range. A click in placement mode hangs using this.
    this.placement = null;

    // Reusable translucent ghost. Built EAGERLY ([27]), hidden, at a nominal
    // canvas size: its material is the only transparent / DoubleSide /
    // depthWrite:false material in the scene and has no map, so it is a program
    // no other material shares. Built lazily, the first time the player aimed at
    // a wall while carrying paid a real GLSL compile + link mid-gesture — several
    // dropped frames at exactly the moment the preview is supposed to appear.
    // Existing in the scene from startup also lets main.js warm it (along with
    // everything else) via renderer.compile() before the first frame is drawn.
    // The box is resized on demand in _showGhost; only the geometry changes, the
    // material and therefore the program never do.
    this.ghost = null;
    this._ghostDims = null;
    if (this.scene) this._buildGhost(GHOST_DIMS.width, GHOST_DIMS.height, GHOST_DIMS.depth);

    // Optional callback fired whenever a canvas changes grab/hang state (grab,
    // release, hang, take-down). Persistence (issue [07]) uses this to trigger a
    // debounced save; left null it is a no-op.
    this.onChange = null;

    this._bindInput();
  }

  _emitChange() {
    if (typeof this.onChange === 'function') {
      try {
        this.onChange();
      } catch (err) {
        console.warn('[gallery] grab onChange handler failed:', err.message);
      }
    }
  }

  /** True if the given rigid-body handle is a canvas currently hung on a wall. */
  isHung(handle) {
    return this.hung.has(handle);
  }

  /**
   * Register an already-hung canvas body (restored from persisted state, issue
   * [07]) so take-down can find it. The body must already be Fixed at its hung
   * pose with its dynamic gravity/damping set (piles.js does this), so a later
   * take-down returns a normal dynamic canvas.
   * @param {RAPIER.RigidBody} body
   */
  registerHung(body) {
    this.hung.set(body.handle, { body });
  }

  /**
   * Register the canvas mesh↔body pairs as grabbable. Call after they spawn.
   * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }[]} pairs
   */
  setPairs(pairs) {
    this.grabbable.clear();
    for (const pair of pairs) this.grabbable.set(pair.body.handle, pair);
  }

  /**
   * Register one newly-spawned canvas as grabbable without disturbing the rest
   * (issue [11], live folder watching — a file dropped into the folder spawns a
   * single canvas mid-session).
   * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }} pair
   */
  addPair(pair) {
    this.grabbable.set(pair.body.handle, pair);
  }

  /**
   * Forget a canvas whose file was deleted (issue [11]) so no dangling grab
   * state survives its removal. Clears it out of every map the controller keeps,
   * and — if it was the one being carried — tears the carry down cleanly (drops
   * the held reference, cancels any pending placement, hides the ghost) before
   * the caller removes the body from the world and the mesh from the scene. Safe
   * to call whether the canvas was held, hung, or loose.
   * @param {RAPIER.RigidBody} body
   */
  forgetBody(body) {
    const handle = body.handle;
    if (this.held && this.held.body.handle === handle) {
      this.held = null;
      this.placement = null;
      this.wedgeTimer = 0;
      this._hideGhost();
    }
    this.hung.delete(handle);
    this.grabbable.delete(handle);
  }

  _bindInput() {
    if (!this.dom || typeof this.dom.addEventListener !== 'function') return;
    this.dom.addEventListener('mousedown', (e) => {
      // Only while pointer-locked, and only the primary button.
      if (document.pointerLockElement !== this.dom) return;
      if (e.button !== 0) return;
      this.interact();
    });
    // Scroll to resize a hung canvas under the crosshair (issue [10]). Only
    // while pointer-locked, and only over a hung piece — loose/carried canvases
    // ignore the wheel. preventDefault stops the page from scrolling under us.
    this.dom.addEventListener(
      'wheel',
      (e) => {
        if (document.pointerLockElement !== this.dom) return;
        const hit = this._castCenterRay(PICKUP_RANGE);
        if (!hit) return;
        const body = hit.collider.parent();
        if (!body || !this.hung.has(body.handle)) return;
        e.preventDefault();
        this.scaleHung(body, e.deltaY);
      },
      { passive: false }
    );
  }

  /**
   * The contextual hint for what a click would do right now, as the exact phrase
   * the HUD (issue [08]) shows near the bottom of the screen, or null when no
   * interaction applies (and the line should hide). This mirrors the resolution
   * in `interact()`/`_tryGrabOrTakedown()`: carrying → "click to hang" in
   * placement mode, else "click to drop"; idle → cast the same pickup ray and
   * report "click to take down" over a hung canvas or "click to pick up" over a
   * loose one. A hung canvas also resizes on scroll (issue [10]), so its hint
   * carries both verbs. Called each frame from main.js.
   *
   * Hint and click agree because all three casts — this one, refreshPlacement()
   * and interact() — read the same camera pose: the *rendered* (interpolated)
   * one. main.js runs renderInterpolated(alpha) → refreshPlacement() →
   * getHudState() and then leaves the camera there, and yaw/pitch only reach the
   * camera through _syncCamera, so a mousedown between frames sees exactly the
   * pose the last frame drew. (Before issue [28] the placement cast ran inside
   * the sub-step loop off the raw physics pose, so the hint and the click could
   * disagree by up to a step of camera travel — ~8 cm at walk speed — which made
   * this line chatter near a target's edge.)
   * @returns {string|null}
   */
  getHudState() {
    if (this.held) {
      return this.placement ? 'click to hang' : 'click to drop';
    }
    const hit = this._castCenterRay(PICKUP_RANGE);
    if (!hit) return null;
    const body = hit.collider.parent();
    if (!body) return null;
    if (this.hung.has(body.handle)) return 'click to take down · scroll to resize';
    if (this.grabbable.has(body.handle)) return 'click to pick up';
    return null;
  }

  /** Resolve one click against the current state. Exposed for headless tests. */
  interact() {
    if (this.held) {
      // In placement mode a click hangs; otherwise it drops.
      if (this.placement) this._hang();
      else this.release();
    } else {
      this._tryGrabOrTakedown();
    }
  }

  /**
   * Centre-screen raycast (with the ray direction baked into `_dir`). Returns the
   * closest intersection (collider, timeOfImpact, normal) within `maxToi`, or
   * null. `excludeBody` is dropped from the cast — used so the carried canvas
   * never occludes its own placement ray.
   */
  _castCenterRay(maxToi, excludeBody = null) {
    _dir.set(0, 0, -1).applyQuaternion(this.camera.quaternion);
    const o = this.camera.position;
    if (!_ray) _ray = new RAPIER.Ray({ x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: 0 });
    const ray = _ray;
    ray.origin.x = o.x;
    ray.origin.y = o.y;
    ray.origin.z = o.z;
    ray.dir.x = _dir.x;
    ray.dir.y = _dir.y;
    ray.dir.z = _dir.z;
    // solid=true: a hit right at a surface still registers; the closest collider
    // wins so a wall between the player and a target correctly blocks it.
    //
    // The camera sits *inside* the player's own capsule (eye offset < capsule
    // half-height + radius). With solid=true a ray originating inside a shape
    // reports an immediate toi=0 self-hit, which would shadow every canvas and
    // wall. The player capsule is the only KINEMATIC body (canvases are dynamic,
    // walls fixed), so EXCLUDE_KINEMATIC drops exactly that self-hit and nothing
    // else.
    return this.world.castRayAndGetNormal(
      ray,
      maxToi,
      true,
      RAPIER.QueryFilterFlags.EXCLUDE_KINEMATIC,
      undefined,
      undefined,
      excludeBody || undefined
    );
  }

  /** Not carrying: take a hung canvas down, or grab a loose one, under the crosshair. */
  _tryGrabOrTakedown() {
    const hit = this._castCenterRay(PICKUP_RANGE);
    if (!hit) return;
    const body = hit.collider.parent();
    if (!body) return;
    if (this.hung.has(body.handle)) {
      this._takedown(body);
      return;
    }
    const pair = this.grabbable.get(body.handle);
    if (!pair) return; // hit a wall / the floor / something ungrabbable
    this._grab(body);
  }

  _grab(body) {
    const pair = this.grabbable.get(body.handle);
    this.held = {
      body,
      // Scaled dims (issue [10]) so a resized piece taken down and re-hung keeps
      // its size: the ghost previews the true size and the flush offset uses the
      // scaled depth. Native for an unscaled canvas (scale 1).
      dims: pair ? scaledDimsOf(pair.mesh) : { width: 1, height: 1, depth: 0.05 },
      savedGravity: body.gravityScale(),
      savedLinDamp: body.linearDamping(),
      savedAngDamp: body.angularDamping(),
    };
    // Float freely while carried; damping would fight the velocity controller.
    body.setGravityScale(0, true);
    body.setLinearDamping(0);
    body.setAngularDamping(0);
    body.wakeUp();
    this.wedgeTimer = 0;
    this.placement = null;
    this._emitChange();
  }

  /** Drop the held canvas, keeping its current velocity (no throw impulse). */
  release() {
    if (!this.held) return;
    const { body, savedGravity, savedLinDamp, savedAngDamp } = this.held;
    body.setGravityScale(savedGravity, true);
    body.setLinearDamping(savedLinDamp);
    body.setAngularDamping(savedAngDamp);
    // Leave linvel/angvel as-is: the carried momentum becomes the drop.
    this.held = null;
    this.wedgeTimer = 0;
    this.placement = null;
    this._hideGhost();
    this._emitChange();
  }

  /** Hang the carried canvas flush on the wall using the cached placement pose. */
  _hang() {
    if (!this.held || !this.placement) return;
    const { body, savedGravity, savedLinDamp, savedAngDamp } = this.held;
    const { center, quat } = this.placement;

    // Become immovable and snap flush to the wall. setTranslation/setRotation
    // reposition a Fixed body directly (it teleports regardless of overlap with
    // other hung pieces — overlap is allowed for now).
    body.setLinvel({ x: 0, y: 0, z: 0 }, false);
    body.setAngvel({ x: 0, y: 0, z: 0 }, false);
    body.setBodyType(RAPIER.RigidBodyType.Fixed, true);
    body.setTranslation({ x: center.x, y: center.y, z: center.z }, true);
    body.setRotation({ x: quat.x, y: quat.y, z: quat.z, w: quat.w }, true);
    // This ran from a mousedown handler, i.e. between frames and outside the
    // sub-step loop, so the mesh's interpolation prev-pose still holds the
    // carried pose. Snap it (issue [28]) or the next syncPiles lerps the canvas
    // from mid-air to the wall across one frame — a visible smear on every hang.
    resetPrevPose(this.grabbable.get(body.handle));

    // Restore the canvas's original dynamics onto the body so a later take-down
    // returns to a normal dynamic canvas (gravity/damping the piles gave it).
    body.setGravityScale(savedGravity, false);
    body.setLinearDamping(savedLinDamp);
    body.setAngularDamping(savedAngDamp);

    this.hung.set(body.handle, { body });
    this.held = null;
    this.placement = null;
    this.wedgeTimer = 0;
    this._hideGhost();
    this._emitChange();
  }

  /** Take a hung canvas off the wall directly into carry mode. */
  _takedown(body) {
    this.hung.delete(body.handle);
    body.setBodyType(RAPIER.RigidBodyType.Dynamic, true);
    body.setLinvel({ x: 0, y: 0, z: 0 }, true);
    body.setAngvel({ x: 0, y: 0, z: 0 }, true);
    // Fixed→Dynamic, from a mousedown handler (issue [28]). The body does not
    // move here, but while it hung it was skipped as immobile, so its prev-pose
    // is as old as the moment it went up (or absent entirely, for a canvas
    // restored hung from disk). Snapping it stops the first interpolated frame
    // of the carry from starting somewhere else in the room.
    resetPrevPose(this.grabbable.get(body.handle));
    // _grab reads the (restored) gravity/damping, zeroes them for carrying, and
    // seeds held.dims — a clean hand-off into the carried state.
    this._grab(body);
  }

  /**
   * Resize a hung canvas in place from a wheel delta (issue [10]). Scaling is
   * uniform (aspect ratio locked) and multiplicative in the wheel delta, clamped
   * to [MIN_SCALE, MAX_SCALE] of the native size. No-op unless the body is
   * actually hung (loose/carried canvases don't respond to scroll). Exposed for
   * headless tests. Returns the resulting scale.
   * @param {RAPIER.RigidBody} body  A currently-hung canvas body.
   * @param {number} wheelDelta  event.deltaY: negative scrolls up (grow).
   * @returns {number} the applied scale.
   */
  scaleHung(body, wheelDelta) {
    const pair = this.grabbable.get(body.handle);
    if (!pair || !this.hung.has(body.handle)) return 1;
    const oldScale = scaleOf(pair.mesh);
    // Scroll up (deltaY < 0) grows; a constant ratio per notch feels uniform at
    // any size and can never reach or cross zero.
    const factor = Math.exp(-wheelDelta * SCALE_SENSITIVITY);
    const newScale = clamp(oldScale * factor, MIN_SCALE, MAX_SCALE);
    if (newScale === oldScale) return oldScale; // already clamped at an extreme
    this._applyScale(pair, newScale);
    this._emitChange();
    return newScale;
  }

  /**
   * Apply a new uniform scale to a hung canvas: rescale the mesh, resize the
   * collider's half-extents to match, and slide the (Fixed) body along its front
   * normal so the back face stays flush on the wall as the depth changes.
   * @param {{ mesh: THREE.Mesh, body: RAPIER.RigidBody }} pair
   * @param {number} newScale
   */
  _applyScale(pair, newScale) {
    const { mesh, body } = pair;
    const native = dimsOf(mesh); // native (unscaled) geometry dimensions
    const oldScale = scaleOf(mesh);

    // Front (+Z) points out along the wall's inward normal; the back face sits on
    // the wall. Depth scales with the piece, so its centre must move by half the
    // depth change along that normal to keep the back face on the same plane.
    const r = body.rotation();
    _scaleQ.set(r.x, r.y, r.z, r.w);
    _scaleN.set(0, 0, 1).applyQuaternion(_scaleQ);
    const halfDepthDelta = (native.depth * (newScale - oldScale)) / 2;
    const t = body.translation();
    const nx = t.x + _scaleN.x * halfDepthDelta;
    const ny = t.y + _scaleN.y * halfDepthDelta;
    const nz = t.z + _scaleN.z * halfDepthDelta;
    body.setTranslation({ x: nx, y: ny, z: nz }, true);

    // Collider half-extents track the scaled box so physics (take-down, ray hits)
    // matches the visible size.
    const collider = body.collider(0);
    if (collider) {
      collider.setHalfExtents({
        x: (native.width / 2) * newScale,
        y: (native.height / 2) * newScale,
        z: (native.depth / 2) * newScale,
      });
    }

    // Uniform mesh scale locks the aspect ratio; record it for persistence [07].
    mesh.scale.set(newScale, newScale, newScale);
    mesh.userData.scale = newScale;
    // Another between-frames teleport (wheel handler): move the mesh onto the
    // new centre and snap its prev-pose with it, so the next syncPiles does not
    // lerp the piece across the depth step (issue [28]). This also clears the
    // "settled" flag, which the hung body would otherwise keep — syncPiles skips
    // hung bodies entirely, so without the reset the mesh would simply never be
    // told the body had moved.
    resetPrevPose(pair);
  }

  /**
   * Drive the held body's velocity toward the carry point and toward facing the
   * camera. Call once per fixed physics sub-step, *before* world.step(), so the
   * step integrates and collision-resolves the motion — and so the camera pose
   * it reads is the truthful physics one, not an interpolated render pose.
   *
   * The wall-placement preview is deliberately NOT refreshed here; it is a
   * render-side concern and lives in refreshPlacement(), called once per frame
   * (issue [28]).
   * @param {number} dt  Sub-step time in seconds (for the wedge timer).
   */
  update(dt) {
    if (!this.held) return;
    const { body } = this.held;

    // --- Position: proportional velocity toward the carry point. ---
    _dir.set(0, 0, -1).applyQuaternion(this.camera.quaternion);
    _target.copy(this.camera.position).addScaledVector(_dir, HOLD_DISTANCE);
    const p = body.translation();
    _toTarget.set(_target.x - p.x, _target.y - p.y, _target.z - p.z);
    const dist = _toTarget.length();

    _toTarget.multiplyScalar(FOLLOW_STIFFNESS);
    const speed = _toTarget.length();
    if (speed > MAX_FOLLOW_SPEED) _toTarget.multiplyScalar(MAX_FOLLOW_SPEED / speed);
    body.setLinvel({ x: _toTarget.x, y: _toTarget.y, z: _toTarget.z }, true);

    // --- Orientation: face the player (front +Z toward the camera). ---
    const qTarget = this.camera.quaternion;
    const r = body.rotation();
    _qCur.set(r.x, r.y, r.z, r.w);
    _qErr.copy(qTarget).multiply(_qCur.invert()); // world-space shortest-arc delta
    if (_qErr.w < 0) {
      _qErr.set(-_qErr.x, -_qErr.y, -_qErr.z, -_qErr.w); // ensure angle <= pi
    }
    const w = Math.min(1, Math.max(-1, _qErr.w));
    const sinHalf = Math.sqrt(1 - w * w);
    if (sinHalf < 1e-4) {
      body.setAngvel({ x: 0, y: 0, z: 0 }, true);
    } else {
      const angle = 2 * Math.acos(w);
      _axis.set(_qErr.x / sinHalf, _qErr.y / sinHalf, _qErr.z / sinHalf);
      _axis.multiplyScalar(angle * ORIENT_STIFFNESS);
      const aSpeed = _axis.length();
      if (aSpeed > MAX_ANGULAR_SPEED) _axis.multiplyScalar(MAX_ANGULAR_SPEED / aSpeed);
      body.setAngvel({ x: _axis.x, y: _axis.y, z: _axis.z }, true);
    }

    // --- Auto-drop if wedged out of reach for a sustained time. ---
    if (dist > WEDGE_DISTANCE) {
      this.wedgeTimer += dt;
      if (this.wedgeTimer >= WEDGE_TIME) this.release();
    } else {
      this.wedgeTimer = 0;
    }
  }

  /**
   * Refresh the wall-placement preview (the cached hang pose + the ghost) for
   * this frame. Call once per frame from main.js, *after*
   * player.renderInterpolated(alpha) and before grab.getHudState().
   *
   * This used to live inside update(), i.e. inside the fixed sub-step loop
   * (issue [28]), which was wrong twice over: on a zero-step frame — roughly 60%
   * of frames at 144 Hz — it did not run at all, so the ghost froze on the wall
   * while the interpolated camera kept moving; and when it did run it was
   * computed from the raw physics camera pose while the frame rendered the
   * interpolated one, so the ghost slid against the wall in proportion to walk
   * speed. Once per frame from the pose actually being rendered fixes both, and
   * puts the placement cast on the same pose as the HUD hint and the click.
   */
  refreshPlacement() {
    if (!this.held) {
      this.placement = null;
      this._hideGhost();
      return;
    }
    this._updatePlacement();
  }

  /**
   * Cast the centre ray (excluding the carried body) and, if it lands on a
   * hangable wall in range, compute + cache the flush placement pose and show the
   * ghost. Otherwise clears placement and hides the ghost.
   */
  _updatePlacement() {
    const body = this.held.body;
    const hit = this._castCenterRay(PLACEMENT_RANGE, body);
    if (!hit || !this._isHangableWall(hit)) {
      this.placement = null;
      this._hideGhost();
      return;
    }

    // Hit point: camera origin + ray dir * time-of-impact (_dir was set by the
    // cast). The wall's inward normal points into the room — the direction the
    // artwork's front (+Z) should face.
    _hitPoint.copy(this.camera.position).addScaledVector(_dir, hit.timeOfImpact);
    _n.set(hit.normal.x, hit.normal.y, hit.normal.z).normalize();

    // Orthonormal basis with the local +Z mapped to the wall normal and up kept
    // roughly world-up (walls have near-horizontal normals, so this is stable).
    _xAxis.copy(_up).cross(_n).normalize();
    _yAxis.copy(_n).cross(_xAxis).normalize();
    _basis.makeBasis(_xAxis, _yAxis, _n);
    const quat = (this.placement && this.placement.quat) || new THREE.Quaternion();
    quat.setFromRotationMatrix(_basis);

    // Push the centre off the wall so the back face sits WALL_OFFSET proud of it.
    const { depth } = this.held.dims;
    const center = (this.placement && this.placement.center) || new THREE.Vector3();
    center.copy(_hitPoint).addScaledVector(_n, depth / 2 + WALL_OFFSET);

    this.placement = { center, quat };
    this._showGhost(center, quat);
  }

  /** True if the ray hit a wall (near-horizontal normal) and not a canvas. */
  _isHangableWall(hit) {
    if (Math.abs(hit.normal.y) > WALL_NORMAL_MAX_Y) return false; // floor/ceiling
    const body = hit.collider.parent();
    if (!body) return false;
    // A hung or loose canvas is never a wall, even though its face is vertical.
    if (this.grabbable.has(body.handle)) return false;
    return true;
  }

  _showGhost(center, quat) {
    if (!this.scene) return;
    const { width, height, depth } = this.held.dims;
    if (
      !this.ghost ||
      !this._ghostDims ||
      this._ghostDims.width !== width ||
      this._ghostDims.height !== height ||
      this._ghostDims.depth !== depth
    ) {
      this._buildGhost(width, height, depth);
    }
    this.ghost.position.copy(center);
    this.ghost.quaternion.copy(quat);
    this.ghost.visible = true;
  }

  _buildGhost(width, height, depth) {
    if (!this.ghost) {
      const material = new THREE.MeshBasicMaterial({
        color: 0x66ccff,
        transparent: true,
        opacity: 0.35,
        depthWrite: false,
        side: THREE.DoubleSide,
      });
      this.ghost = new THREE.Mesh(new THREE.BoxGeometry(width, height, depth), material);
      this.ghost.renderOrder = 999; // draw over the world so the preview reads
      this.ghost.visible = false; // shown only once there is a placement to preview
      this.scene.add(this.ghost);
    } else {
      this.ghost.geometry.dispose();
      this.ghost.geometry = new THREE.BoxGeometry(width, height, depth);
    }
    this._ghostDims = { width, height, depth };
  }

  _hideGhost() {
    if (this.ghost) this.ghost.visible = false;
  }
}

/** Read a canvas mesh's box dimensions (BoxGeometry records its parameters). */
function dimsOf(mesh) {
  const p = mesh && mesh.geometry && mesh.geometry.parameters;
  if (p && p.width != null) {
    return { width: p.width, height: p.height, depth: p.depth };
  }
  return { width: 1, height: 1, depth: 0.05 };
}

/** The canvas's current uniform scale (issue [10]); defaults to native (1). */
function scaleOf(mesh) {
  const s = mesh && mesh.userData && mesh.userData.scale;
  return typeof s === 'number' && s > 0 ? s : 1;
}

/** Native box dims multiplied by the mesh's current uniform scale (issue [10]). */
function scaledDimsOf(mesh) {
  const d = dimsOf(mesh);
  const s = scaleOf(mesh);
  return { width: d.width * s, height: d.height * s, depth: d.depth * s };
}
