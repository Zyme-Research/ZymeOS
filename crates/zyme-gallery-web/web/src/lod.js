import * as THREE from 'three';
import { loadCappedTexture, createLimiter, FULL_EDGE } from './gallery.js';

// Distance-based texture streaming (issue [12], rebuilt in issue [26]).
//
// Every canvas is created on a small always-resident THUMB texture (see
// gallery.js / canvas.js). This manager watches the camera and keeps a
// higher-resolution FULL texture only on the nearest handful of canvases,
// swapping it onto the front-face material as a canvas comes close and releasing
// it as it moves away. That bounds VRAM to roughly
//   (all thumbnails) + (NEAR_COUNT + LRU_CAPACITY) × (one full texture)
// no matter how many images the folder holds — the uncapped source is never
// uploaded, and only a fixed budget of full-res textures is ever GPU-resident.
//
// The manager is deliberately decoupled from physics and grab: it only reads
// each mesh's world position (kept current by syncPiles) and writes the front
// material's `map`. Swapping the map is invisible to every other system.
//
// --- What issue [26] changed, and why -------------------------------------
// An audit simulated this ranking against the real 77-canvas layout: walking
// forward 18 m triggered 43 FULL loads (392 MB, ~104 MB/s), a forward/back walk
// re-loaded 33 files it had just discarded, and a single 0.15 s tick peaked at
// 12 concurrent promotions — each one a ~10 MB download, a main-thread
// downscale, and a synchronous texImage2D + generateMipmap *inside*
// renderer.render(). That is the walk-correlated frame spike. Five changes:
//
//   1. Loads are capped at MAX_IN_FLIGHT concurrent, so a 12-promotion tick
//      spreads out instead of landing at once.
//   2. Completed textures queue and are promoted at most UPLOADS_PER_FRAME per
//      frame, with renderer.initTexture() called from here — outside the render
//      call — so no upload ever happens mid-draw.
//   3. Demoted textures go into a small LRU instead of being disposed, so
//      turning around re-promotes for free (no fetch, no decode, no upload).
//   4. The distance gate has real hysteresis. MAX_FULL_DISTANCE = 12 used to
//      gate the *whole* promotion expression including the sticky branch, so a
//      canvas sitting at 12 m flipped tier on sub-centimetre camera movement.
//      Promotion now needs ≤ PROMOTE_DISTANCE, demotion needs > DEMOTE_DISTANCE.
//   5. `update` takes the raw physics eye position, not the interpolated render
//      camera pose, which jitters by centimetres frame to frame.
// The FULL tier is also mipmap-free (it is only ever viewed close up) and the
// `front.needsUpdate = true` assignments are gone: swapping `material.map`
// between two textures with identical properties needs no program change, and
// the assignment forced a full getParameters() rebuild, cache-key rebuild,
// program-cache scan and uniform refresh on every single swap.

// How many canvases hold a FULL texture at once. 12 × a 1024px-capped,
// mipmap-free texture is ~63 MB of VRAM; raise for beefier GPUs, lower for
// tighter budgets.
const NEAR_COUNT = 12;
// Sticky slots past NEAR_COUNT: a canvas that already has its FULL texture keeps
// it until it falls beyond rank (NEAR_COUNT + HYSTERESIS). Without this a canvas
// hovering on the boundary would thrash load/dispose as the player shifts.
const HYSTERESIS = 4;
// Distance gate (metres), with a 2 m dead band. A canvas must come within
// PROMOTE_DISTANCE to earn a FULL texture and must retreat past
// DEMOTE_DISTANCE to lose it; in between, it keeps whatever it has.
const PROMOTE_DISTANCE = 11;
const DEMOTE_DISTANCE = 13;
// Re-evaluate at ~7 Hz rather than every frame; distances change slowly relative
// to the frame rate and the sort is O(n log n).
const UPDATE_INTERVAL = 0.15;
// Concurrent FULL loads. Everything downstream of a load (decode, upload) is
// serialised anyway, so a deep pipeline only buys latency and memory pressure.
const MAX_IN_FLIGHT = 3;
// GPU promotions per frame. texImage2D of a 1024px texture is the single most
// expensive thing this manager does; one per frame turns a 12-upload spike into
// a 12-frame ramp that is invisible at 60 Hz.
const UPLOADS_PER_FRAME = 1;
// Decoded-but-demoted FULL textures kept alive for a cheap re-promotion. 6 ×
// ~5 MB ≈ 31 MB on top of the near set — the price of walking back the way you
// came without re-paying the whole pipeline.
const LRU_CAPACITY = 6;

export class LODManager {
  /**
   * @param {THREE.WebGLRenderer} [renderer]  Used to force texture uploads
   *   outside renderer.render(). Without it the textures still work — three
   *   uploads them lazily on first draw, i.e. the old mid-render behaviour.
   */
  constructor(renderer = null) {
    // mesh -> { pair, url, front, want, full, loading, pending }
    //   want    'full' | 'thumb'  — the tier the last evaluation asked for
    //   full    the streamed FULL texture, or null
    //   loading a FULL load is in flight (or queued behind the concurrency gate)
    //   pending a decoded FULL texture is waiting in the upload queue
    this.entries = new Map();
    this.renderer = renderer;
    this._accum = 0;
    this._pos = new THREE.Vector3();
    this._ranked = [];
    this._limit = createLimiter(MAX_IN_FLIGHT);
    // Decoded textures waiting for their one-per-frame GPU upload.
    this._uploadQueue = [];
    // url -> texture, in least-recently-used-first insertion order.
    this._lru = new Map();
    // Textures already pushed to the GPU, so a re-promotion from the LRU can
    // skip the upload budget entirely.
    this._uploaded = new WeakSet();
  }

  /** Register the initial batch of canvases. */
  setPairs(pairs) {
    for (const pair of pairs) this.addPair(pair);
  }

  /** Register one canvas (initial load or a live-added file, issue [11]). */
  addPair(pair) {
    const { mesh } = pair;
    this.entries.set(mesh, {
      pair,
      url: mesh.userData.url,
      front: mesh.userData.frontMaterial,
      want: 'thumb',
      full: null,
      loading: false,
      pending: false,
    });
  }

  /**
   * Stop tracking a removed canvas and free its FULL texture. The THUMB is owned
   * by the mesh's userData and disposed by the caller's mesh teardown; disposing
   * the FULL here (and any cached copy of it, and clearing userData.fullTexture)
   * keeps that teardown simple and releases the VRAM immediately.
   */
  forget(pair) {
    const entry = this.entries.get(pair.mesh);
    if (!entry) return;
    if (entry.full) {
      entry.full.dispose();
      entry.full = null;
      pair.mesh.userData.fullTexture = null;
    }
    const cached = this._lru.get(entry.url);
    if (cached) {
      cached.dispose();
      this._lru.delete(entry.url);
    }
    this.entries.delete(pair.mesh);
  }

  /**
   * Re-evaluate which canvases should hold a FULL texture, and spend this
   * frame's GPU upload budget.
   *
   * @param {THREE.Vector3} eye  The player's *raw physics* eye position — not
   *   camera.position, which by the time this runs holds the interpolated render
   *   pose and jitters by centimetres frame to frame, enough to flip a canvas
   *   sitting on the distance boundary (issue [26]).
   * @param {number} dt
   */
  update(eye, dt) {
    // Uploads are budgeted per *frame*, so this runs before the throttle.
    this._drainUploads();

    this._accum += dt;
    if (this._accum < UPDATE_INTERVAL) return;
    // Subtract the interval (modulo, so a long stall can't leave a multi-interval
    // debt) instead of zeroing — issue [24]. Zeroing re-phase-locks the ticker to
    // the frame it fired on, and this manager shares its 0.15 s period with the
    // lighting rig's fixture ranking; both zeroed, both fed the same delta in the
    // same order, they fired on the same frame forever and stacked their costs
    // into a 7 Hz spike train. Keeping the phase (plus the half-interval seed on
    // the lighting side) interleaves them.
    this._accum %= UPDATE_INTERVAL;
    if (this.entries.size === 0) return;

    const ranked = this._ranked;
    ranked.length = 0;
    for (const entry of this.entries.values()) {
      const d = entry.pair.mesh.getWorldPosition(this._pos).distanceTo(eye);
      ranked.push({ entry, d });
    }
    ranked.sort((a, b) => a.d - b.d);

    for (let rank = 0; rank < ranked.length; rank++) {
      const { entry, d } = ranked[rank];
      const hasFull = entry.full != null || entry.loading || entry.pending;
      // Hysteresis on both axes: a canvas that already holds (or is fetching) a
      // FULL texture keeps it out to the demote distance and the sticky rank
      // margin; a fresh one has to come inside both the promote distance and the
      // near set to earn one.
      const wantFull = hasFull
        ? d <= DEMOTE_DISTANCE && rank < NEAR_COUNT + HYSTERESIS
        : d <= PROMOTE_DISTANCE && rank < NEAR_COUNT;
      entry.want = wantFull ? 'full' : 'thumb';
      this._reconcile(entry);
    }
  }

  // Spend this frame's upload budget. Entries whose tier changed while they sat
  // in the queue are recycled into the LRU rather than uploaded — they cost
  // nothing to keep and may well be wanted again in a second.
  _drainUploads() {
    let budget = UPLOADS_PER_FRAME;
    while (budget > 0 && this._uploadQueue.length > 0) {
      const { entry, mesh, texture } = this._uploadQueue.shift();
      entry.pending = false;
      if (!this.entries.has(mesh)) {
        texture.dispose(); // canvas was removed while this decoded
        continue;
      }
      if (entry.want !== 'full' || entry.full) {
        this._cache(entry.url, texture);
        continue; // no GPU work done, so no budget spent
      }
      this._upload(texture);
      this._attach(entry, mesh, texture);
      budget--;
    }
  }

  // The one place texImage2D happens. Called from update(), which main.js runs
  // well before renderer.render(), so the upload never lands mid-draw.
  _upload(texture) {
    if (this._uploaded.has(texture)) return;
    if (this.renderer) this.renderer.initTexture(texture);
    this._uploaded.add(texture);
  }

  _attach(entry, mesh, texture) {
    entry.full = texture;
    mesh.userData.fullTexture = texture;
    // No `needsUpdate` here: both tiers are plain mapped textures with identical
    // material-relevant properties, so the program and its uniforms are already
    // correct. Setting it would bump material.version and force a full
    // getParameters()/cache-key/program-scan/uniform refresh per swap.
    entry.front.map = texture;
  }

  // --- Retired-texture LRU ---------------------------------------------------

  _cache(url, texture) {
    if (this._lru.has(url)) {
      // A newer copy already cached (can only happen if a load raced a cache
      // hit); keep the cached one and drop this duplicate.
      texture.dispose();
      return;
    }
    this._lru.set(url, texture);
    while (this._lru.size > LRU_CAPACITY) {
      const oldest = this._lru.keys().next().value;
      this._lru.get(oldest).dispose();
      this._lru.delete(oldest);
    }
  }

  // Take a texture back out of the cache, refreshing nothing — removal from the
  // Map is enough, since re-insertion on the next demotion puts it at the end.
  _uncache(url) {
    const texture = this._lru.get(url);
    if (texture) this._lru.delete(url);
    return texture || null;
  }

  // Bring an entry's actual texture into line with its desired tier. Handles the
  // load-in-flight races: a canvas can be demoted (or removed) while its FULL is
  // still decoding or waiting to upload, so every stage re-checks `want`.
  _reconcile(entry) {
    const { mesh } = entry.pair;
    if (entry.want === 'full') {
      if (entry.full) {
        if (entry.front.map !== entry.full) entry.front.map = entry.full;
        return;
      }
      if (entry.loading || entry.pending) return;

      // Cheap path: we retired this texture recently and still have it.
      const cached = this._uncache(entry.url);
      if (cached) {
        if (this._uploaded.has(cached)) {
          this._attach(entry, mesh, cached); // already resident, free swap
        } else {
          entry.pending = true;
          this._uploadQueue.push({ entry, mesh, texture: cached });
        }
        return;
      }

      entry.loading = true;
      this._limit(() => {
        // Demoted or removed while queued behind the concurrency gate — never
        // start the fetch at all.
        if (!this.entries.has(mesh) || entry.want !== 'full') return null;
        // No mip chain on the FULL tier: it is only ever shown close up, so the
        // smaller levels are never sampled and building them is pure cost.
        return loadCappedTexture(entry.url, FULL_EDGE, {
          tier: 'full',
          mipmaps: false,
        });
      })
        .then((result) => {
          entry.loading = false;
          if (!result) return;
          const { texture } = result;
          if (!this.entries.has(mesh)) {
            texture.dispose();
            return;
          }
          // Decoded but not yet uploaded — the upload queue owns it from here,
          // including deciding it is no longer wanted.
          entry.pending = true;
          this._uploadQueue.push({ entry, mesh, texture });
        })
        .catch((err) => {
          entry.loading = false;
          console.warn(`[lod] full-res load failed for ${entry.url}:`, err.message);
        });
    } else if (entry.full) {
      // Wants THUMB: swap the thumbnail back in and retire the FULL texture to
      // the LRU rather than disposing it, so walking back re-promotes for free.
      entry.front.map = mesh.userData.thumbTexture;
      this._cache(entry.url, entry.full);
      entry.full = null;
      mesh.userData.fullTexture = null;
    }
  }
}
