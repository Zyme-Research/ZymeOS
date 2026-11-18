// Client half of live folder watching (issue [11]). Opens a single Server-Sent
// Events stream to the dev server (see vite.gallery-plugin.js /api/events) and
// turns each add/remove frame the server pushes into a callback. The transport
// is SSE, not a WebSocket: one long-lived EventSource, automatic reconnection
// built in, and no handshake beyond a plain GET.
//
// This module owns only the wire: parsing frames and dispatching to handlers.
// What an add/remove actually does to the scene (spawn a canvas into the pile /
// despawn one wherever it is) lives at the spawn seam in main.js, which holds
// the scene, world, grab controller, and the live pair list.

const EVENTS_ENDPOINT = '/api/events';

/**
 * @typedef {Object} LiveAddEvent
 * @property {'add'} type
 * @property {string} filename
 * @property {string} url
 */

/**
 * Subscribe to the live folder-watch stream.
 *
 * @param {{ onAdd: (e: {filename:string,url:string}) => void,
 *           onRemove: (e: {filename:string}) => void }} handlers
 * @returns {EventSource|null}  The stream (call `.close()` to stop), or null in a
 *   non-browser environment where EventSource is unavailable.
 */
export function connectLiveWatch({ onAdd, onRemove }) {
  if (typeof EventSource === 'undefined') return null;

  const source = new EventSource(EVENTS_ENDPOINT);

  source.onmessage = (event) => {
    let msg;
    try {
      msg = JSON.parse(event.data);
    } catch {
      return; // ignore malformed frames (e.g. a stray heartbeat comment)
    }
    if (!msg || typeof msg.filename !== 'string') return;
    if (msg.type === 'add' && typeof msg.url === 'string') {
      if (typeof onAdd === 'function') onAdd(msg);
    } else if (msg.type === 'remove') {
      if (typeof onRemove === 'function') onRemove(msg);
    }
  };

  // EventSource reconnects on its own after a dropped connection, so an error is
  // not fatal — just note it once. (It fires on every reconnect attempt while the
  // server is down; keep it quiet to avoid flooding the console.)
  let warned = false;
  source.onerror = () => {
    if (!warned) {
      console.warn('[gallery] live-watch stream interrupted; will auto-reconnect');
      warned = true;
    }
  };
  source.onopen = () => {
    warned = false;
  };

  return source;
}
