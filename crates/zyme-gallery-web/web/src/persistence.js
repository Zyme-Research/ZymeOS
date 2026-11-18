import * as THREE from 'three';

// Client half of persistent gallery state (issue [07]). The gallery remembers
// itself: every canvas's pose and hung-vs-loose status is snapshotted and saved
// through the dev-server endpoint (see vite.gallery-plugin.js), and restored on
// the next load. This module owns the *saving* half — snapshotting the live
// world into the on-disk schema, debounced autosaves on change, settle saves as
// piles come to rest, and a best-effort save on page unload. Loading +
// reconciliation lives at the spawn seam (src/piles.js reconcileState /
// spawnGallery); the two halves share the JSON schema documented below.
//
// Schema (data/state.json), keyed by filename:
//   {
//     "version": 1,
//     "canvases": {
//       "<filename>": {
//         "hung":     boolean,             // hung flush on a wall vs loose
//         "position": { x, y, z },         // rigid-body translation, metres
//         "rotation": { x, y, z, w },      // rigid-body rotation, quaternion
//         "wall":     { x, y, z } | null,  // wall inward normal for hung pieces
//         "scale":    number               // reserved for issue [10]; default 1
//       }
//     }
//   }

const STATE_ENDPOINT = '/api/state';
const DEFAULT_DEBOUNCE_MS = 2000; // the Spec's ~2s; batches rapid changes

const _q = new THREE.Quaternion();
const _frontNormal = new THREE.Vector3();

/**
 * The empty/default state — also what every failure path resolves to so a
 * missing or unreadable file never blocks startup.
 */
export function emptyState() {
  return { version: 1, canvases: {} };
}

/**
 * Fetch the persisted state snapshot. Never rejects: any error (offline, 500,
 * malformed) resolves to the empty state so the gallery still loads (it just
 * starts fresh, everything in the pile).
 * @returns {Promise<{ version: number, canvases: Object }>}
 */
export async function fetchState() {
  try {
    const res = await fetch(STATE_ENDPOINT, { cache: 'no-store' });
    if (!res.ok) return emptyState();
    const parsed = await res.json();
    if (parsed && typeof parsed === 'object' && parsed.canvases) return parsed;
    return emptyState();
  } catch (err) {
    console.warn('[gallery] could not fetch state:', err.message);
    return emptyState();
  }
}

/**
 * Build the on-disk state object from the live canvas bodies. Only filenames
 * that currently exist (have a spawned body) are written, so images whose files
 * were deleted are pruned from the state the moment we save.
 *
 * @param {{ mesh: THREE.Mesh, body: import('@dimforge/rapier3d-compat').RigidBody }[]} pairs
 * @param {(handle: number) => boolean} isHung  Reports whether a body handle is hung.
 * @returns {{ version: number, canvases: Object }}
 */
export function snapshotState(pairs, isHung) {
  const canvases = {};
  for (const { mesh, body } of pairs) {
    const filename = mesh && mesh.userData && mesh.userData.filename;
    if (!filename) continue;
    const t = body.translation();
    const r = body.rotation();
    const hung = typeof isHung === 'function' ? !!isHung(body.handle) : false;
    const scale =
      mesh.userData && mesh.userData.scale != null ? mesh.userData.scale : 1;

    let wall = null;
    if (hung) {
      // The canvas front (+Z) faces out along the wall's inward normal; recover
      // it from the saved rotation so the attachment is captured explicitly.
      _q.set(r.x, r.y, r.z, r.w);
      _frontNormal.set(0, 0, 1).applyQuaternion(_q);
      wall = { x: _frontNormal.x, y: _frontNormal.y, z: _frontNormal.z };
    }

    canvases[filename] = {
      hung,
      position: { x: t.x, y: t.y, z: t.z },
      rotation: { x: r.x, y: r.y, z: r.z, w: r.w },
      wall,
      scale,
    };
  }
  return { version: 1, canvases };
}

/**
 * Owns the write side: a debounced autosave plus a best-effort unload save.
 *
 * Wire-up (main.js): construct with a snapshot function, then call
 * `scheduleSave()` on every layout change — hang / take-down / release events
 * from the grab controller, pile-settle transitions from the loop, and once
 * after the initial spawn (to persist fresh pile placements and prune deleted
 * entries even if nothing else ever moves).
 */
export class StatePersistence {
  /**
   * @param {() => ({version:number, canvases:Object}|null)} snapshotFn  Returns
   *   the current state to persist (or null to skip a save).
   * @param {{ endpoint?: string, debounceMs?: number }} [opts]
   */
  constructor(snapshotFn, { endpoint = STATE_ENDPOINT, debounceMs = DEFAULT_DEBOUNCE_MS } = {}) {
    this.snapshotFn = snapshotFn;
    this.endpoint = endpoint;
    this.debounceMs = debounceMs;
    this._timer = null;
    this._bindUnload();
  }

  /** Coalesce rapid changes into one write ~debounceMs after the last change. */
  scheduleSave() {
    if (this._timer) clearTimeout(this._timer);
    this._timer = setTimeout(() => this.save(), this.debounceMs);
  }

  /** Write immediately (cancels any pending debounced save). */
  async save() {
    if (this._timer) {
      clearTimeout(this._timer);
      this._timer = null;
    }
    const state = this._snapshot();
    if (!state) return;
    try {
      await fetch(this.endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(state),
      });
    } catch (err) {
      console.warn('[gallery] state save failed:', err.message);
    }
  }

  _snapshot() {
    try {
      return this.snapshotFn();
    } catch (err) {
      console.warn('[gallery] state snapshot failed:', err.message);
      return null;
    }
  }

  _bindUnload() {
    if (typeof window === 'undefined') return; // headless / SSR guard
    // pagehide fires on tab close and navigation; visibilitychange→hidden is the
    // reliable mobile/bfcache signal. Both flush through sendBeacon so the write
    // survives the page going away.
    window.addEventListener('pagehide', () => this._flushOnUnload());
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', () => {
        if (document.visibilityState === 'hidden') this._flushOnUnload();
      });
    }
  }

  _flushOnUnload() {
    const state = this._snapshot();
    if (!state) return;
    const payload = JSON.stringify(state);
    if (typeof navigator !== 'undefined' && typeof navigator.sendBeacon === 'function') {
      const blob = new Blob([payload], { type: 'application/json' });
      navigator.sendBeacon(this.endpoint, blob);
      return;
    }
    // Fallback: keepalive fetch survives the document being torn down.
    try {
      fetch(this.endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: payload,
        keepalive: true,
      }).catch(() => {});
    } catch {
      /* nothing more we can do as the page unloads */
    }
  }
}
