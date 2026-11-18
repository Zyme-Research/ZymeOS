import * as THREE from 'three';
import './style.css';
import { initRapier, createWorld } from './physics.js';
import { buildLevel } from './level.js';
import { Player } from './player.js';
import { loadGalleryImages, loadGalleryImage } from './gallery.js';
import { spawnGallery, spawnCanvasIntoPile, syncPiles, savePilePrevStates } from './piles.js';
import { GrabController } from './grab.js';
import { LODManager } from './lod.js';
import { fetchState, snapshotState, StatePersistence } from './persistence.js';
import { connectLiveWatch } from './live.js';
import { PerfHUD } from './perf.js';
import { RAPIER } from './physics.js';

// Backing-store cap ([27]). `antialias: true` means a 4× MSAA colour AND depth
// target plus a full-target resolve every frame, so the backing store is the
// single biggest lever on GPU cost here — and this scene is ~2,600 triangles, so
// none of that cost is buying geometric detail. At dpr 2 a 4K window was 14.7 M
// backing-store pixels. 1.5 keeps text and edges visibly crisper than 1.0 (MSAA
// covers the rest) at 44% of the pixels of 2.0.
const MAX_PIXEL_RATIO = 1.5;
const pixelRatio = () => Math.min(window.devicePixelRatio, MAX_PIXEL_RATIO);

// Log which GPU the browser actually handed us ([27]). `powerPreference` is a
// hint, not a guarantee — on hybrid graphics the browser may still route WebGL
// to the integrated adapter — so which one is in use should be an observation,
// not an assumption. WEBGL_debug_renderer_info is absent or redacted in some
// browsers/privacy modes; three's own vendor/renderer strings are the fallback.
function logGraphicsDevice(renderer) {
  try {
    const gl = renderer.getContext();
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    const device = ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : null;
    const vendor = ext ? gl.getParameter(ext.UNMASKED_VENDOR_WEBGL) : null;
    console.log(
      `[gpu] ${device ?? gl.getParameter(gl.RENDERER)}` +
        ` — ${vendor ?? gl.getParameter(gl.VENDOR)}` +
        ` (powerPreference: high-performance, pixelRatio ${renderer.getPixelRatio()})`
    );
  } catch (err) {
    console.warn('[gpu] could not read renderer info:', err?.message ?? err);
  }
}

async function start() {
  // Rapier ships as wasm; load it before touching any physics API.
  await initRapier();

  const app = document.getElementById('app');

  // --- Renderer ---
  // powerPreference ([27]): without it the browser picks the GPU, and on a
  // hybrid-graphics laptop that routinely means the whole app runs on the
  // integrated one. `stencil: false` drops a buffer nothing in this project ever
  // touches (no masking, no portals, no outline pass) — free bandwidth back.
  const renderer = new THREE.WebGLRenderer({
    antialias: true,
    powerPreference: 'high-performance',
    stencil: false,
  });
  renderer.setPixelRatio(pixelRatio());
  renderer.setSize(window.innerWidth, window.innerHeight);
  app.appendChild(renderer.domElement);
  logGraphicsDevice(renderer);

  // --- Scene & camera ---
  const scene = new THREE.Scene();
  scene.background = new THREE.Color('#0b0d10');

  const camera = new THREE.PerspectiveCamera(
    75,
    window.innerWidth / window.innerHeight,
    0.1,
    500
  );

  // --- Physics world (single, shared) ---
  // The world is stepped at a FIXED timestep (see the loop below). Rapier's
  // integrator is stable and deterministic only at a constant dt, so the render
  // loop decouples wall time from sim time with an accumulator + interpolation
  // (issue [18]) rather than stepping once per frame — which stuttered on any
  // display not running at exactly 60 Hz.
  const FIXED_DT = 1 / 60;
  const world = createWorld();
  world.timestep = FIXED_DT;

  // --- Level & player ---
  // buildLevel also places the lighting: a bright hemisphere + ambient fill and a
  // coffered luminous ceiling ([29]). All of it is static, so there is no rig to
  // drive per frame.
  buildLevel(scene, world);
  const player = new Player(camera, world, renderer.domElement);
  player.syncCamera();

  // Grab-and-carry + wall hanging: click a canvas within reach to pick it up and
  // carry it (it stays a live physics body and collides with the world); aim at a
  // wall to preview a hang and click to fix it flush; click a hung canvas to take
  // it back down. The scene is passed so the controller can show its placement
  // ghost. Bodies are registered once they spawn.
  const grab = new GrabController(camera, world, renderer.domElement, scene);

  // Texture streaming (issue [12]): every canvas loads on a small always-resident
  // thumbnail; this manager keeps a higher-res texture only on the nearest few
  // canvases (swapping it onto the front face as you approach and disposing it as
  // you move away), so VRAM stays bounded no matter how many images the folder
  // holds. Driven each frame from the loop after the meshes are synced.
  //
  // The renderer is handed over (issue [26]) so the manager can call
  // renderer.initTexture() itself, from update() — i.e. outside renderer.render()
  // — and budget those uploads to one per frame. Left to three's lazy upload,
  // every promoted texture paid its texImage2D inside the draw call, up to twelve
  // of them in a single frame while walking.
  const lod = new LODManager(renderer);

  // Persistent gallery state (issue [07]): the layout remembers itself. The
  // snapshot reads every live canvas's pose + hung state straight off the
  // physics bodies; saves are debounced (~2s) and triggered by grab/hang/release
  // events, by piles coming to rest, and once after the initial spawn (so fresh
  // pile placements persist and deleted-file entries get pruned). `pilePairs`
  // and `grab` are captured by the closure and are the up-to-date source.
  let pilePairs = [];
  const persistence = new StatePersistence(() =>
    snapshotState(pilePairs, (handle) => grab.isHung(handle))
  );
  grab.onChange = () => persistence.scheduleSave();

  // --- Live folder watching (issue [11]) ---
  // While the game runs, the dev server pushes add/remove events over SSE (see
  // src/live.js). An added file spawns a fresh canvas into the disorganised pile;
  // a deleted file's canvas is removed immediately from wherever it is — held,
  // hung, or loose. Both paths trigger a save so the on-disk state ([07]) tracks
  // the folder (a removed file's entry drops on the next snapshot, which only
  // writes canvases that still have a live body).
  const hasCanvas = (filename) =>
    pilePairs.some((p) => p.mesh.userData.filename === filename);

  function disposeCanvasMesh(mesh) {
    mesh.geometry.dispose();
    // Dispose this canvas's own tier textures (thumb, and full if one was
    // streamed in). The front material's `map` currently points at one of them;
    // the white weave map is shared across every canvas, so it is left alone.
    const { thumbTexture, fullTexture } = mesh.userData;
    if (thumbTexture) thumbTexture.dispose();
    if (fullTexture) fullTexture.dispose();
    const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
    for (const m of materials) m.dispose();
  }

  async function onLiveAdd({ filename, url }) {
    if (hasCanvas(filename)) return; // already present (snapshot/watcher overlap)
    let image;
    try {
      image = await loadGalleryImage(filename, url);
    } catch (err) {
      console.warn(`[gallery] live add "${filename}" failed to load:`, err.message);
      return;
    }
    if (hasCanvas(filename)) {
      image.texture.dispose(); // lost the race with another add; drop the texture
      return;
    }
    const pair = spawnCanvasIntoPile(scene, world, image);
    pilePairs.push(pair);
    grab.addPair(pair);
    lod.addPair(pair);
    console.log(`[gallery] live add: ${filename}`);
    persistence.scheduleSave();
  }

  function onLiveRemove({ filename }) {
    const idx = pilePairs.findIndex((p) => p.mesh.userData.filename === filename);
    if (idx === -1) return;
    const pair = pilePairs[idx];
    const { mesh, body } = pair;
    grab.forgetBody(body); // clears carry/hung/grabbable state cleanly
    lod.forget(pair); // stop streaming + free any full-res texture
    world.removeRigidBody(body); // removes the body and its collider
    scene.remove(mesh);
    disposeCanvasMesh(mesh);
    pilePairs.splice(idx, 1);
    console.log(`[gallery] live remove: ${filename}`);
    persistence.scheduleSave(); // next snapshot omits it → entry drops on disk
  }

  // --- Image ingestion + canvas artwork ---
  // Fetch the folder snapshot AND the persisted state, then reconcile: images
  // with a saved pose are restored exactly (hung ones Fixed to the wall, loose
  // ones dropped at their resting pose), new images fall into disorganised piles
  // the solver settles on load, and state entries whose files are gone spawn
  // nothing. `pilePairs` is synced to the bodies each frame in the loop below.
  let settleWasActive = false; // tracks the awake→all-settled transition for saves
  // Reused callback for the (throttled) settle scan; see the loop. Hoisted so
  // the scan allocates no closure. Every Dynamic body in this world is a canvas
  // — the level is Fixed and the player capsule is kinematic — so the body-type
  // test is the whole filter.
  let anyActive = false;
  const scanActive = (body) => {
    if (body.bodyType() === RAPIER.RigidBodyType.Dynamic) anyActive = true;
  };
  Promise.all([loadGalleryImages(), fetchState()])
    .then(([images, state]) => {
      console.log(`[gallery] loaded ${images.length} image texture(s):`);
      for (const { filename, width, height } of images) {
        console.log(`  • ${filename} — ${width}×${height}px`);
      }
      const { pairs, hungBodies, dropped } = spawnGallery(scene, world, images, state);
      pilePairs = pairs;
      grab.setPairs(pairs);
      lod.setPairs(pairs);
      for (const body of hungBodies) grab.registerHung(body);
      console.log(
        `[gallery] spawned ${pairs.length} canvas body(ies)` +
          ` (${hungBodies.length} hung, ${dropped.length} stale entr${
            dropped.length === 1 ? 'y' : 'ies'
          } pruned)`
      );
      // Persist the reconciled layout even if nothing ever moves (this writes
      // fresh pile assignments and drops the stale entries).
      persistence.scheduleSave();

      // Now that the snapshot has spawned, subscribe to live folder changes.
      // Starting the stream here (not before the spawn) means the initial set is
      // already in `pilePairs`, so the add-handler's duplicate guard can reject
      // any event that overlaps the snapshot.
      connectLiveWatch({ onAdd: onLiveAdd, onRemove: onLiveRemove });
    })
    .catch((err) => {
      console.error('[gallery] image ingestion failed:', err);
    });

  // --- HUD overlay (click to lock) ---
  const overlay = document.createElement('div');
  overlay.id = 'overlay';
  overlay.innerHTML =
    '<h1>zymeGallery</h1>' +
    '<p>Click to play &middot; WASD to move &middot; Mouse to look &middot; Space to jump</p>' +
    '<p>Click a canvas to pick it up &middot; aim at a wall &amp; click to hang it &middot; click a hung piece to take it down</p>' +
    '<p>Press Esc to release the mouse</p>';
  app.appendChild(overlay);

  const crosshair = document.createElement('div');
  crosshair.id = 'crosshair';
  crosshair.style.display = 'none';
  app.appendChild(crosshair);

  // Contextual hint line (issue [08]): one monochrome line near the bottom that
  // tracks the grab state machine — "click to pick up" / "drop" / "hang" / "take
  // down" — and hides when nothing applies. Driven each frame from the loop; we
  // only touch the DOM on a transition (tracked by `lastHud`).
  const hint = document.createElement('div');
  hint.id = 'hint';
  app.appendChild(hint);
  let lastHud = null;

  // Perf HUD (issue [24]): hidden until F3. Samples every frame, redraws a few
  // times a second, and only touches the DOM when the text actually changes.
  const perf = new PerfHUD(renderer, app);

  document.addEventListener('pointerlockchange', () => {
    const locked = document.pointerLockElement === renderer.domElement;
    overlay.classList.toggle('hidden', locked);
    crosshair.style.display = locked ? 'block' : 'none';
  });

  // --- Resize ---
  // setPixelRatio is re-applied here, not just at startup ([27]): devicePixelRatio
  // is not constant. Dragging the window between a HiDPI and a 1× monitor, or
  // changing the browser zoom, changes it and fires a resize — and the old
  // handler only called setSize, so the renderer kept rendering at the ratio it
  // happened to boot with (a stale backing store, either blurry or needlessly
  // huge, until a reload).
  window.addEventListener('resize', () => {
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
    renderer.setPixelRatio(pixelRatio());
    renderer.setSize(window.innerWidth, window.innerHeight);
  });

  // --- Loop ---
  // Fixed-timestep accumulator with render interpolation (issue [18]).
  //
  // Diagnosis: the old loop stepped the physics world exactly once per
  // requestAnimationFrame while the player, camera and held-object spring all
  // advanced by the real wall-clock delta. `world.step()` always integrates a
  // fixed 1/60 s, so on any display not running at exactly 60 Hz the sim clock
  // and the wall clock diverged: dynamic bodies (piles, the carried canvas) ran
  // too fast on >60 Hz and too slow on <60 Hz, the held-object velocity spring —
  // updated per frame but integrated by a fixed 1/60 — had a refresh-rate-
  // dependent effective gain and so overshot/oscillated relative to the camera
  // (reading as "it's colliding with me"), and any frame-time variance (rAF
  // jitter, GC, texture-LOD streaming hitches) made each single step consume an
  // inconsistent slice of real time, so motion visibly stuttered.
  //
  // Fix: accumulate real time and run as many *fixed* 1/60 s sub-steps as it has
  // earned, driving player + grab per sub-step so all three stay on the same
  // clock; then render at a pose interpolated between the last two physics states
  // (alpha = the fraction of a step still owed) so on-screen motion is even at
  // any refresh rate. Look direction is not interpolated, so aiming stays crisp.
  //
  // Time source (issue [24]): the delta comes from the DOMHighResTimeStamp that
  // rAF hands the callback, NOT from THREE.Clock. Clock samples performance.now()
  // at the moment our callback is *dispatched*, so everything the browser ran
  // between vsync and us — batched mousemove dispatch, SSE handlers, resolved LOD
  // texture promises, timers, GC — lands in the delta as noise. Since the
  // accumulator renders a pose that is exactly linear in accumulated time, that
  // noise is the whole error budget: at 5 m/s a 2 ms delta error is ~1 cm of
  // camera position error, oscillating frame to frame. The rAF timestamp is the
  // frame's vsync-stable time and is free — three.js already passes it in.
  // Warm every shader the static scene needs before the first frame is drawn
  // ([27]). At this point the level, the ceiling panels, the light rig and the
  // (hidden) placement ghost are all in the scene, so this compiles and links
  // their programs up front instead of stalling the frame that first draws each
  // one. `compile` walks with scene.traverse, so the invisible ghost is included
  // — that is the whole point, it is the one material the player only ever meets
  // mid-gesture. Canvas materials spawn later, off the ingestion promise.
  renderer.compile(scene, camera);

  const MAX_DT = 1 / 8; // 125 ms: anti-teleport guard only (see below)
  const MAX_SUBSTEPS = 5; // hard cap so a long stall can't spiral into ever more steps
  let accumulator = 0;
  let prevTime; // undefined until the first rAF timestamp arrives

  // Settle-scan cadence (issue [28]). The scan only feeds a ~2 s-debounced save,
  // so per-frame resolution buys literally nothing; 0.2 s is 5 Hz. Seeded off
  // the 0.15 s phase the LOD manager ticks on (and advanced with `%=`, not
  // zeroed) so the two periodic ticks interleave instead of stacking onto the
  // same frame.
  const SETTLE_SCAN_INTERVAL = 0.2;
  // Minimum wall time between settle-triggered saves. Walking through a pile
  // wakes 6–10 canvases continuously, so settleWasActive used to toggle every
  // couple of seconds and fire a 22 KB POST each time — which makes the
  // single-threaded dev server do a synchronous writeFileSync while it is also
  // serving images. A settle that lands inside the cooldown is *remembered*, not
  // dropped: it fires as soon as the cooldown expires (and only while everything
  // is genuinely still), so a resting pose is never lost. Explicit changes —
  // grab, hang, take-down, resize, live add/remove — are not gated at all.
  const SETTLE_SAVE_COOLDOWN = 5;
  let settleAccum = SETTLE_SCAN_INTERVAL * 0.4;
  let settleCooldown = 0;
  let settlePending = false;

  renderer.setAnimationLoop((time) => {
    // First frame has no previous timestamp → zero delta, no sub-steps.
    const rawDt = prevTime === undefined ? 0 : (time - prevTime) / 1000;
    prevTime = time;
    // MAX_DT used to be 1/30 — exactly two 60 Hz vsyncs — so it sat right on the
    // most common hitch in the system: a single dropped frame at 60 Hz measures
    // ~33.4 ms and tripped the clamp, silently deleting simulation time (and two
    // dropped frames deleted a whole physics step). 1/8 s still stops a
    // backgrounded tab from teleporting the player, without clipping ordinary
    // dropped frames.
    const frameDt = Math.min(rawDt, MAX_DT);
    accumulator += frameDt;

    // Reset the camera to the true latest physics pose before the sub-steps so
    // the grab controller reads a truthful camera position (the previous frame
    // left it at an interpolated render pose).
    player.syncCamera();

    let steps = 0;
    while (accumulator >= FIXED_DT && steps < MAX_SUBSTEPS) {
      player.savePrevState();
      savePilePrevStates(pilePairs); // snapshot prev poses for interpolation
      player.update(FIXED_DT);
      grab.update(FIXED_DT); // drive the held canvas's velocity before the step resolves it
      world.step();
      player.syncCamera(); // truthful camera for the next sub-step's grab read
      accumulator -= FIXED_DT;
      steps++;
    }
    // Hit the sub-step cap on a long stall → drop the leftover backlog so the
    // next frame doesn't try to repay an ever-growing time debt. Note we clamp to
    // just under one step rather than to zero: alpha = accumulator / FIXED_DT, so
    // zeroing would render alpha = 0 — the *previous* physics pose — snapping a
    // full step backwards on exactly the frame that was already struggling. Just
    // under a step puts alpha ≈ 1, i.e. the pose we just simulated.
    if (steps === MAX_SUBSTEPS) accumulator = FIXED_DT * 0.999;

    // Render between the last two physics states so motion is smooth even when
    // the refresh rate isn't a multiple of the physics rate.
    const alpha = accumulator / FIXED_DT;
    player.renderInterpolated(alpha);
    // Wall-placement preview (issue [28]). Deliberately *outside* the sub-step
    // loop and *after* the camera has been moved to the pose this frame renders:
    // inside the loop it was skipped entirely on zero-step frames (the ghost
    // froze while the camera kept moving) and was cast from the raw physics pose
    // (the ghost slid on the wall in proportion to walk speed). Running here
    // also puts it on the same pose as getHudState() below and as the mousedown
    // that acts on it.
    grab.refreshPlacement();
    syncPiles(pilePairs, alpha);
    // Stream full-res textures to the nearest canvases. Driven from the raw
    // physics eye position rather than `camera` (issue [26]): the camera was just
    // moved to the interpolated render pose above, which jitters by centimetres
    // frame to frame and can flip a canvas sitting on the tier boundary.
    lod.update(player.getEyePosition(), frameDt);

    // Settle-based save: when the last moving loose canvas comes to rest, persist
    // the settled layout. Dynamic bodies sleep once they stop; the held body
    // stays awake while carried, so this fires once everything is still again
    // after a drop or the initial pile settling — the debounce coalesces it.
    //
    // Two changes from issue [28]: it is throttled to SETTLE_SCAN_INTERVAL, and
    // it asks the island manager rather than polling all 77 canvases. Rapier
    // already tracks which bodies are awake, so forEachActiveRigidBody answers
    // the same question in O(awake) — usually zero — instead of 77 wasm calls
    // every single frame. It has no early exit, but the set it walks is the
    // answer.
    settleAccum += frameDt;
    if (settleAccum >= SETTLE_SCAN_INTERVAL) {
      const sinceLastScan = settleAccum;
      settleAccum %= SETTLE_SCAN_INTERVAL;
      settleCooldown = Math.max(0, settleCooldown - sinceLastScan);

      anyActive = false;
      world.forEachActiveRigidBody(scanActive);

      if (settleWasActive && !anyActive) settlePending = true;
      settleWasActive = anyActive;
      if (settlePending && !anyActive && settleCooldown === 0) {
        persistence.scheduleSave();
        settlePending = false;
        settleCooldown = SETTLE_SAVE_COOLDOWN;
      }
    }

    // HUD hint: query the grab state only while locked (otherwise the click-to-
    // play overlay owns the screen); update the element only on a change.
    const locked = document.pointerLockElement === renderer.domElement;
    const hudState = locked ? grab.getHudState() : null;
    if (hudState !== lastHud) {
      lastHud = hudState;
      hint.textContent = hudState || '';
      hint.style.display = hudState ? 'block' : 'none';
    }

    renderer.render(scene, camera);

    // Sample after the draw so renderer.info describes the frame just rendered.
    // The HUD gets the true, unclamped frame time — clamping is a simulation
    // guard and must not hide a real hitch from the instrumentation.
    perf.update(rawDt * 1000, steps);
  });
}

start().catch((err) => {
  console.error('Failed to start zymeGallery:', err);
});
