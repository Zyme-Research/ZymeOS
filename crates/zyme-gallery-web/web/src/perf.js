// Perf HUD (issue [24]) — press F3 to toggle.
//
// The project had zero instrumentation, which made every performance claim
// unfalsifiable. This is a deliberately tiny always-sampling, rarely-drawing
// overlay:
//
//   • sampling runs every frame (one write into a preallocated ring buffer, no
//     allocation, no maths), so the frame-time statistics are real and are
//     already warm the instant the HUD is toggled on;
//   • the statistics and the DOM text are only computed a few times a second,
//     and the element is only written when the composed text actually changed.
//
// Nothing here allocates per frame — the ring buffer and the scratch array used
// for the percentile sort are allocated once in the constructor.

// ~3 s of history at 60 Hz. Long enough for a meaningful 1% low, short enough
// that the numbers still respond to what you are doing right now.
const SAMPLE_COUNT = 180;
// How often the text is recomposed and (maybe) written to the DOM.
const TEXT_INTERVAL_MS = 250;

export class PerfHUD {
  /**
   * @param {THREE.WebGLRenderer} renderer  read for renderer.info each refresh
   * @param {HTMLElement} parent            element to append the overlay to
   */
  constructor(renderer, parent) {
    this.renderer = renderer;

    this.el = document.createElement('div');
    this.el.id = 'perf';
    this.el.style.display = 'none';
    parent.appendChild(this.el);

    this.visible = false;

    this._samples = new Float64Array(SAMPLE_COUNT); // frame times, ms
    this._scratch = new Float64Array(SAMPLE_COUNT); // sorted copy, refresh only
    this._head = 0;
    this._count = 0;
    this._steps = 0; // physics sub-steps taken last frame
    this._textAccum = TEXT_INTERVAL_MS;
    this._text = '';

    this._onKeyDown = (e) => {
      if (e.code !== 'F3') return;
      e.preventDefault(); // some browsers bind F3 to find-again
      this.toggle();
    };
    window.addEventListener('keydown', this._onKeyDown);
  }

  toggle(force) {
    this.visible = force === undefined ? !this.visible : !!force;
    this.el.style.display = this.visible ? 'block' : 'none';
    // Refresh on the very next frame rather than waiting out the interval.
    this._textAccum = TEXT_INTERVAL_MS;
  }

  /**
   * Record one rendered frame. Call once per frame *after* renderer.render(), so
   * renderer.info reflects the frame just drawn.
   * @param {number} frameMs  true (unclamped) wall time since the last frame
   * @param {number} steps    physics sub-steps run this frame
   */
  update(frameMs, steps) {
    this._samples[this._head] = frameMs;
    this._head = (this._head + 1) % SAMPLE_COUNT;
    if (this._count < SAMPLE_COUNT) this._count++;
    this._steps = steps;

    if (!this.visible) return;
    this._textAccum += frameMs;
    if (this._textAccum < TEXT_INTERVAL_MS) return;
    this._textAccum = 0;
    this._refresh();
  }

  // Compose the text from the sampled history + renderer.info, and write it only
  // if it differs from what the element already shows.
  _refresh() {
    const n = this._count;
    if (n === 0) return;

    let sum = 0;
    for (let i = 0; i < n; i++) {
      const v = this._samples[i];
      this._scratch[i] = v;
      sum += v;
    }
    const avg = sum / n;

    // 1% low: the mean of the slowest 1% of frames (at least one sample). This
    // is the number that correlates with felt stutter — the average can look
    // perfect while every seventh frame is a spike.
    const sorted = this._scratch.subarray(0, n);
    sorted.sort();
    const worst = Math.max(1, Math.round(n / 100));
    let lowSum = 0;
    for (let i = n - worst; i < n; i++) lowSum += sorted[i];
    const low = lowSum / worst;

    const info = this.renderer.info;
    const programs = info.programs ? info.programs.length : 0;
    const text =
      `frame   ${avg.toFixed(2)} ms   ${(1000 / avg).toFixed(0)} fps\n` +
      `1% low  ${low.toFixed(2)} ms   ${(1000 / low).toFixed(0)} fps\n` +
      `steps   ${this._steps}\n` +
      `calls   ${info.render.calls}\n` +
      `tris    ${info.render.triangles}\n` +
      `progs   ${programs}\n` +
      `tex     ${info.memory.textures}\n` +
      `geo     ${info.memory.geometries}`;

    if (text !== this._text) {
      this._text = text;
      this.el.textContent = text;
    }
  }

  dispose() {
    window.removeEventListener('keydown', this._onKeyDown);
    this.el.remove();
  }
}
