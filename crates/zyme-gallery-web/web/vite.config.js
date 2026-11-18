// Zyme's, not zymeGallery's: its vite.config.js loaded the dev-server plugin
// (vite.gallery-plugin.js), which isn't shipped; `zyme-gallery-web` serves its
// four routes instead. What's kept is the build target, so the top-level await
// in the Rapier init survives the bundle. `zbuild` runs `npx vite build` here
// at package time; the output, dist/, is packaged to
// /usr/share/zyme-gallery-web/web.
import { defineConfig } from 'vite';

export default defineConfig({
  build: {
    target: 'esnext',
  },
});
