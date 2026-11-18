import * as THREE from 'three';
import { RAPIER } from './physics.js';

// First-person player: a Rapier capsule driven by a KinematicCharacterController.
// Look is pointer-lock mouse, movement is WASD relative to facing, Space jumps,
// and gravity is integrated manually into a vertical velocity (the character
// controller itself only resolves collisions, it doesn't apply forces).

// Tuning (metres / seconds). Chosen to feel close to the three.js games_fps
// example: brisk walk, snappy but not floaty jump.
const CAPSULE_RADIUS = 0.3;
const CAPSULE_HALF_HEIGHT = 0.6; // cylinder half-height; total height = 1.8m
const EYE_OFFSET = 0.6; // camera height above capsule centre
const MOVE_SPEED = 5.0;
const JUMP_SPEED = 7.5;
const GRAVITY = 20.0;
const MOUSE_SENSITIVITY = 0.002;
const SPAWN = { x: 0, y: CAPSULE_HALF_HEIGHT + CAPSULE_RADIUS + 0.2, z: 8 };

// Shape-cast skin width for the character controller. The capsule is kept this
// far off every surface it resolves against; measured to drop the irreducible
// bare-floor cast noise from 2.84 mm to 2.34 mm peak-to-peak vs the old 0.01
// (issue [25]).
const CONTROLLER_OFFSET = 0.02;
// Max drop (metres) the controller resolves as a single-step snap instead of a
// fall. 0.4 teleported the player down anything up to a 40cm ledge; 0.05 is
// just enough to keep the capsule glued to the floor across collider seams.
const SNAP_TO_GROUND = 0.05;

// --- The one reversible feel decision from issue [25] ---------------------
// Loose artwork does not obstruct the player. Every canvas lying on the floor
// is a ~5cm Dynamic slab, and 69 of them sit flat across the spawn block; the
// capsule used to ride up over each one and drop off the far side, which
// measured 195.8 mm of vertical peak-to-peak movement on a straight 600-step
// walk versus 2.9 mm on the bare level — by far the largest single cause of
// walk jitter. Excluding Dynamic bodies from the controller's movement
// resolution means you now walk *through* art on the floor (and through the
// piece you are carrying, which would otherwise clip into the capsule whenever
// you look down past about -60°). Clarity and smoothness beat the trip hazard.
//
// This is expressed as a Rapier query-filter flag rather than collision groups
// on purpose: canvases flip between Dynamic (loose/carried) and Fixed (hung on
// a wall) at runtime in grab.js, and the flag tracks that automatically — hung
// art and all level geometry stay perfectly solid, with no bookkeeping on the
// hang/take-down paths. Set to false to get the old trip-over-everything feel.
const WALK_THROUGH_LOOSE_ART = true;

// Scratch reused every frame so the hot path (update runs once per fixed
// sub-step, _syncCamera several times per frame) allocates nothing — see the
// perf audit, issue [19]. Matches the module-scratch pattern in grab.js/piles.js.
const _forward = new THREE.Vector3();
const _right = new THREE.Vector3();
const _wish = new THREE.Vector3();
const _euler = new THREE.Euler(0, 0, 0, 'YXZ');
const _eye = new THREE.Vector3();

export class Player {
  constructor(camera, world, domElement) {
    this.camera = camera;
    this.world = world;
    this.dom = domElement;

    // Facing at spawn. yaw is the single source of truth for BOTH the movement
    // basis (see update: forward = -sin/-cos yaw) and the camera euler, so this
    // rotates the whole controller — strafe and forward stay square to the view.
    // 0 gives forward = (0,0,-1): from the south strip at z=8, that looks north
    // up the hall past the spawn block. The old Math.PI claimed to do this but
    // is +z, which pointed straight at the south boundary wall 4m away.
    this.yaw = 0;
    this.pitch = 0;
    this.verticalVelocity = 0;
    this.keys = new Set();
    this.locked = false;

    // Previous physics-step translation, for render interpolation (issue [18]).
    // Seeded to the spawn so the first frame interpolates against a sane value.
    this.prevTranslation = { x: SPAWN.x, y: SPAWN.y, z: SPAWN.z };

    this._createBody();
    this._createController();
    this._bindInput();
    this._syncCamera();
  }

  _createBody() {
    const bodyDesc = RAPIER.RigidBodyDesc.kinematicPositionBased().setTranslation(
      SPAWN.x,
      SPAWN.y,
      SPAWN.z
    );
    this.body = this.world.createRigidBody(bodyDesc);

    const colliderDesc = RAPIER.ColliderDesc.capsule(
      CAPSULE_HALF_HEIGHT,
      CAPSULE_RADIUS
    );
    this.collider = this.world.createCollider(colliderDesc, this.body);
  }

  _createController() {
    const controller = this.world.createCharacterController(CONTROLLER_OFFSET);
    controller.setUp({ x: 0, y: 1, z: 0 });
    // No autostep. This level is entirely flat — LAYOUT_MAP in levelData.js has
    // no platform or ramp cells, so there is no step geometry to climb — and the
    // old enableAutostep(0.4, 0.2, true) passed includeDynamicBodies: true,
    // which is what let the capsule climb art on the floor (it doubled the worst
    // vertical pop: 77.5 mm with, 44.4 mm without). Zero functional loss here;
    // re-enable it (with includeDynamicBodies false) if steps are ever added.
    controller.enableSnapToGround(SNAP_TO_GROUND);
    // Only has any effect if WALK_THROUGH_LOOSE_ART is turned back off — with
    // Dynamic bodies filtered out, the controller collects no dynamic contacts
    // to push against.
    controller.setApplyImpulsesToDynamicBodies(true);
    controller.setSlideEnabled(true);
    this.controller = controller;

    // Obstacle filter for computeColliderMovement. Undefined = everything in the
    // world is an obstacle (the old behaviour).
    this.moveFilter = WALK_THROUGH_LOOSE_ART
      ? RAPIER.QueryFilterFlags.EXCLUDE_DYNAMIC
      : undefined;
  }

  _bindInput() {
    this.dom.addEventListener('click', () => {
      if (!this.locked) {
        const p = this.dom.requestPointerLock();
        if (p && typeof p.catch === 'function') {
          p.catch((err) => console.warn('requestPointerLock rejected:', err));
        }
      }
    });

    document.addEventListener('pointerlockchange', () => {
      this.locked = document.pointerLockElement === this.dom;
    });

    document.addEventListener('pointerlockerror', (e) => {
      console.warn('pointerlockerror', e);
    });

    document.addEventListener('mousemove', (e) => {
      if (!this.locked) return;
      this.yaw -= e.movementX * MOUSE_SENSITIVITY;
      this.pitch -= e.movementY * MOUSE_SENSITIVITY;
      const limit = Math.PI / 2 - 0.01;
      this.pitch = Math.max(-limit, Math.min(limit, this.pitch));
    });

    window.addEventListener('keydown', (e) => {
      this.keys.add(e.code);
      if (e.code === 'Space') e.preventDefault();
    });
    window.addEventListener('keyup', (e) => this.keys.delete(e.code));
  }

  _isGrounded() {
    return this.controller.computedGrounded();
  }

  update(dt) {
    // --- Horizontal input, relative to yaw ---
    const forward = _forward.set(-Math.sin(this.yaw), 0, -Math.cos(this.yaw));
    const right = _right.set(Math.cos(this.yaw), 0, -Math.sin(this.yaw));

    const wish = _wish.set(0, 0, 0);
    if (this.keys.has('KeyW')) wish.add(forward);
    if (this.keys.has('KeyS')) wish.sub(forward);
    if (this.keys.has('KeyD')) wish.add(right);
    if (this.keys.has('KeyA')) wish.sub(right);
    if (wish.lengthSq() > 0) wish.normalize();

    const grounded = this._isGrounded();

    // --- Vertical (gravity + jump) ---
    if (grounded && this.verticalVelocity <= 0) {
      this.verticalVelocity = -1; // small downward bias keeps snap-to-ground stable
      if (this.keys.has('Space')) {
        this.verticalVelocity = JUMP_SPEED;
      }
    } else {
      this.verticalVelocity -= GRAVITY * dt;
    }

    const desired = {
      x: wish.x * MOVE_SPEED * dt,
      y: this.verticalVelocity * dt,
      z: wish.z * MOVE_SPEED * dt,
    };

    this.controller.computeColliderMovement(this.collider, desired, this.moveFilter);
    const corrected = this.controller.computedMovement();

    const t = this.body.translation();
    this.body.setNextKinematicTranslation({
      x: t.x + corrected.x,
      y: t.y + corrected.y,
      z: t.z + corrected.z,
    });
  }

  // Snapshot the current body translation as the "previous" physics state, for
  // render interpolation (issue [18]). Call once per fixed sub-step, right before
  // world.step(), so after the last sub-step of a frame prevTranslation is the
  // position one step behind the current one.
  savePrevState() {
    const t = this.body.translation();
    this.prevTranslation.x = t.x;
    this.prevTranslation.y = t.y;
    this.prevTranslation.z = t.z;
  }

  // Call after world.step() so the camera reflects the resolved position. Places
  // the camera at the exact current physics position (used inside the sub-step
  // loop so the grab controller reads a truthful camera pose).
  syncCamera() {
    this._syncCamera(1);
  }

  // Place the camera at a position interpolated between the previous and current
  // physics translations (issue [18]). `alpha` in [0, 1) is the fraction of a
  // fixed step still owed to the accumulator; this is what the frame actually
  // renders, so camera *motion* stays smooth at any refresh rate. Look direction
  // (yaw/pitch) is driven live by the mouse and is never interpolated, so aiming
  // keeps zero added latency.
  renderInterpolated(alpha) {
    this._syncCamera(alpha);
  }

  /**
   * The eye position at the *true* physics state, with no render interpolation
   * (issue [26]). Systems that make discrete decisions from distance — the
   * texture LOD streamer above all — must read this, not camera.position: by the
   * time they run, the camera holds a pose interpolated by `alpha`, which
   * wanders a few centimetres frame to frame and is enough to flip a canvas
   * sitting on a tier boundary back and forth. Returns a shared scratch vector,
   * so copy it if you need to keep it.
   *
   * @param {THREE.Vector3} [target]
   * @returns {THREE.Vector3}
   */
  getEyePosition(target = _eye) {
    const t = this.body.translation();
    return target.set(t.x, t.y + EYE_OFFSET, t.z);
  }

  _syncCamera(alpha = 1) {
    const t = this.body.translation();
    let x = t.x;
    let y = t.y;
    let z = t.z;
    if (alpha < 1) {
      const p = this.prevTranslation;
      x = p.x + (t.x - p.x) * alpha;
      y = p.y + (t.y - p.y) * alpha;
      z = p.z + (t.z - p.z) * alpha;
    }
    this.camera.position.set(x, y + EYE_OFFSET, z);

    _euler.set(this.pitch, this.yaw, 0, 'YXZ');
    this.camera.quaternion.setFromEuler(_euler);
  }
}
