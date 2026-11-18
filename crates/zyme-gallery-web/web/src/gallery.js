import * as THREE from 'three';

// Client half of the image-ingestion pipeline. Fetches the folder snapshot from
// the dev-server middleware (see vite.gallery-plugin.js) and decodes each image
// into a three.js texture.
//
// Pixel dimensions are read from the decoded bitmap (its intrinsic width/height)
// rather than being hardcoded — every later system that sizes artwork must
// derive size from these real dimensions. When the server serves a downscaled
// derivative it reports the *original* dimensions in a header, so the aspect
// ratio still comes from the real source frame, not from the derivative.
//
// VRAM efficiency (issue [12]): source images are ~2400×3000px, but every
// artwork hangs at a ~1m longest edge in the room, so uploading the full frame
// wastes an order of magnitude of GPU memory. Instead we decode two capped
// tiers — a small always-resident THUMB and an on-demand FULL — and stream the
// full tier to only the nearest few canvases (see src/lod.js). The uncapped
// frame is never uploaded to the GPU.
//
// Decode cost (issue [26]): the old path was
//   fetch(no-store) → 10 MB PNG → createImageBitmap → 27.5 MB ImageBitmap
//   → main-thread canvas drawImage downscale → CanvasTexture
// Three of those stages ran on the main thread, and up to twelve could land in
// one frame while walking. Now:
//   • the fetch is plain and cacheable (the server serves immutable, versioned
//     URLs), so a re-promotion is a cache hit rather than a re-download;
//   • it asks for a `tier` derivative, so the bytes are ~150 KB already at the
//     tier's cap rather than a ~10 MB original;
//   • the downscale happens *inside* createImageBitmap via resizeWidth/
//     resizeHeight, which the browser runs off the main thread, and the bitmap
//     goes straight into a THREE.Texture — no intermediate full-size bitmap, no
//     drawImage, and no retained canvas backing store.
// `imageOrientation: 'flipY'` (with texture.flipY = false) does the vertical
// flip during that same decode: UNPACK_FLIP_Y_WEBGL is not reliably honoured for
// ImageBitmap sources, which is why the old code routed through a canvas at all.

const IMAGE_LIST_ENDPOINT = '/api/images';

// Longest-edge caps, in pixels. THUMB is loaded for every canvas up front and
// stays resident; FULL is streamed to the nearest canvases by the LOD manager
// and disposed when they move away. 1024px is already indistinguishable from the
// 2400px source on a ~1m canvas at gallery viewing distance.
//
// These MUST stay in step with TIERS in vite.derivatives.js: the server caps its
// derivatives to the same numbers, which makes the client-side resize below a
// no-op on the common path.
export const THUMB_EDGE = 256;
export const FULL_EDGE = 1024;

// Concurrent decodes during the initial folder load. The old code fired
// `Promise.all` over all 77 images at once while the render loop was already
// running, so the player could be walking through 77 simultaneous multi-MB
// fetches and decodes. A handful in flight saturates the connection and the
// decoder without starving the frame.
const STARTUP_CONCURRENCY = 5;

/**
 * @typedef {Object} GalleryImage
 * @property {string} filename   Stable identity key used by all later systems.
 * @property {string} url        Path the dev server serves the bytes from.
 * @property {THREE.Texture} texture  The always-resident THUMB-tier texture.
 * @property {number} width      Intrinsic (uncapped) pixel width.
 * @property {number} height     Intrinsic (uncapped) pixel height.
 */

/**
 * A FIFO concurrency gate. `limit(fn)` queues `fn` and resolves with its result
 * once at most `max` tasks are running. FIFO matters: the queue preserves the
 * caller's ordering, which is how the startup load stays in priority order.
 *
 * @param {number} max
 * @returns {<T>(task: () => Promise<T>) => Promise<T>}
 */
export function createLimiter(max) {
  let active = 0;
  const queue = [];

  const pump = () => {
    while (active < max && queue.length > 0) {
      const { task, resolve, reject } = queue.shift();
      active++;
      Promise.resolve()
        .then(task)
        .then(resolve, reject)
        .finally(() => {
          active--;
          pump();
        });
    }
  };

  return (task) =>
    new Promise((resolve, reject) => {
      queue.push({ task, resolve, reject });
      pump();
    });
}

/**
 * Fetch the current folder snapshot: `[{ filename, url }]`.
 * @returns {Promise<Array<{ filename: string, url: string }>>}
 */
export async function fetchImageList() {
  // The snapshot itself stays uncached — it is the thing that hands out the
  // versioned, immutable image URLs, so it must always be current.
  const res = await fetch(IMAGE_LIST_ENDPOINT, { cache: 'no-store' });
  if (!res.ok) {
    throw new Error(`GET ${IMAGE_LIST_ENDPOINT} failed: ${res.status}`);
  }
  return res.json();
}

// Ask the server for a downscaled derivative. The URL already carries `?v=`, so
// append rather than assume.
function tierUrl(url, tier) {
  return url + (url.includes('?') ? '&' : '?') + 'tier=' + encodeURIComponent(tier);
}

// Longest-edge fit, never enlarging.
function fitEdge(w, h, maxEdge) {
  const scale = Math.min(1, maxEdge / Math.max(w, h));
  return [Math.max(1, Math.round(w * scale)), Math.max(1, Math.round(h * scale))];
}

function headerInt(res, name) {
  const raw = res.headers.get(name);
  const n = raw == null ? NaN : Number(raw);
  return Number.isFinite(n) && n > 0 ? n : 0;
}

/**
 * Fetch and decode one image, downscaled so its longest edge is at most
 * `maxEdge` pixels, into a three.js texture. The downscale runs inside
 * `createImageBitmap`, off the main thread, and the bitmap is handed straight to
 * the texture — nothing full-size is ever materialised on the main thread.
 *
 * @param {string} url
 * @param {number} maxEdge  Longest-edge cap in pixels.
 * @param {{ tier?: string, mipmaps?: boolean }} [options]
 *   `tier` asks the server for its matching pre-downscaled derivative.
 *   `mipmaps` false skips the mip chain entirely (the FULL tier is only ever
 *   viewed close up, so building one is pure cost — issue [26]).
 * @returns {Promise<{ texture: THREE.Texture, width: number, height: number }>}
 *   `width`/`height` are the image's intrinsic (uncapped) pixel dimensions.
 */
export async function loadCappedTexture(url, maxEdge, options = {}) {
  const { tier = null, mipmaps = true } = options;
  const requestUrl = tier ? tierUrl(url, tier) : url;
  // No `cache` option: the default lets the HTTP cache answer, which is the
  // whole point — the server marks these immutable and versions them by mtime.
  const res = await fetch(requestUrl);
  if (!res.ok) throw new Error(`GET ${requestUrl} failed: ${res.status}`);
  const blob = await res.blob();

  // Served-bytes dimensions, when the server knows them: they let the decode and
  // the resize happen in a single createImageBitmap call.
  const servedW = headerInt(res, 'X-Image-Width');
  const servedH = headerInt(res, 'X-Image-Height');
  const sourceW = headerInt(res, 'X-Source-Width');
  const sourceH = headerInt(res, 'X-Source-Height');

  let bitmap;
  let srcW;
  let srcH;

  if (servedW && servedH) {
    const [w, h] = fitEdge(servedW, servedH, maxEdge);
    bitmap = await createImageBitmap(blob, {
      resizeWidth: w,
      resizeHeight: h,
      resizeQuality: 'high',
      imageOrientation: 'flipY',
      premultiplyAlpha: 'none',
    });
    srcW = sourceW || servedW;
    srcH = sourceH || servedH;
  } else {
    // No dimension headers (no derivative cache, or a plain static host): we have
    // to measure the image before we can size the resize. Decode once to read the
    // dimensions, then resize from that bitmap — still off the main thread, and
    // the oversized intermediate is closed immediately. The flip is applied on
    // the final call only, so it is never applied twice.
    const decoded = await createImageBitmap(blob, { premultiplyAlpha: 'none' });
    srcW = decoded.width;
    srcH = decoded.height;
    const [w, h] = fitEdge(srcW, srcH, maxEdge);
    bitmap = await createImageBitmap(decoded, {
      resizeWidth: w,
      resizeHeight: h,
      resizeQuality: 'high',
      imageOrientation: 'flipY',
      premultiplyAlpha: 'none',
    });
    decoded.close();
  }

  const texture = new THREE.Texture(bitmap);
  // The bitmap was decoded already flipped, so three must not try to flip it
  // again (and cannot reliably do so for an ImageBitmap source anyway).
  texture.flipY = false;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.generateMipmaps = mipmaps;
  texture.minFilter = mipmaps ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter;
  texture.magFilter = THREE.LinearFilter;
  // Anisotropy only buys anything with a mip chain to sample between.
  if (mipmaps) texture.anisotropy = 4;
  texture.needsUpdate = true;
  return { texture, width: srcW, height: srcH };
}

/**
 * Load a single image into a GalleryImage at the always-resident THUMB tier.
 * Used both by the initial snapshot loader below and by live folder watching
 * (issue [11]), which needs to bring in one freshly-added file without
 * re-fetching the whole folder. The full-resolution tier is streamed in later
 * on demand by the LOD manager (src/lod.js). Rejects if the image fails to
 * decode so the caller can skip a bad/partial file.
 *
 * @param {string} filename
 * @param {string} url
 * @returns {Promise<GalleryImage>}
 */
export async function loadGalleryImage(filename, url) {
  const { texture, width, height } = await loadCappedTexture(url, THUMB_EDGE, {
    tier: 'thumb',
  });
  return { filename, url, texture, width, height };
}

/**
 * Take a snapshot of the configured folder and load every image as a texture.
 * Individual failures are logged and skipped so one bad file can't sink the
 * whole gallery.
 *
 * Loads run through a FIFO concurrency gate (issue [26]) rather than one big
 * `Promise.all`: main.js starts the render loop without awaiting this, so an
 * unbounded fan-out meant the player was walking while every image in the folder
 * was mid-fetch and mid-decode. FIFO keeps the folder's own order — which is the
 * order piles are filled in — so the canvases nearest the spawn resolve first.
 *
 * @returns {Promise<GalleryImage[]>}
 */
export async function loadGalleryImages() {
  const list = await fetchImageList();
  const limit = createLimiter(STARTUP_CONCURRENCY);

  const results = await Promise.all(
    list.map(({ filename, url }) =>
      limit(() =>
        loadGalleryImage(filename, url).catch((err) => {
          console.warn(`[gallery] skipping "${filename}":`, err.message);
          return null;
        })
      )
    )
  );

  return results.filter(Boolean);
}
