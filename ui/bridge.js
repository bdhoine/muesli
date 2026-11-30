// How a page talks to the engine. Inside the app (Tauri) through two commands, `view` and
// `intent`, and the `state-changed` event. In the simulator (a plain browser) through
// `/api/view/<window>`, `/api/intent` and a change counter it polls.
//
// The page never decides anything: it asks for its window's view state and sends intents back.
(function () {
  const tauri = window.__TAURI__;
  const params = new URLSearchParams(location.search);

  function windowLabel() {
    if (!tauri) return params.get("window") || "main";
    try {
      return tauri.window.getCurrentWindow().label;
    } catch (_) {
      return window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label || "main";
    }
  }

  const label = windowLabel();

  async function view() {
    if (tauri) return tauri.core.invoke("view", { window: label });
    const reply = await fetch(`/api/view/${label}`);
    return reply.json();
  }

  async function send(intent) {
    if (tauri) return tauri.core.invoke("intent", { intent });
    await fetch("/api/intent", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(intent) });
  }

  /** Calls `refresh` whenever the engine says something changed. */
  function onChange(refresh) {
    if (tauri) {
      tauri.event.listen("state-changed", refresh);
      return;
    }
    let seen = null;
    async function poll() {
      try {
        const reply = await fetch("/api/version");
        const { version } = await reply.json();
        if (version !== seen) {
          seen = version;
          refresh();
        }
      } catch (_) {
        /* the simulator restarted; keep trying */
      }
      setTimeout(poll, 200);
    }
    poll();
  }

  /** Where a page loads a screenshot from: the view says "shots/<meeting id>/<file>". The app
   * serves them through its `muesli-shot:` protocol; the simulator under /shots/. */
  function shotUrl(src) {
    if (tauri) return tauri.core.convertFileSrc(src.replace(/^shots\//, ""), "muesli-shot");
    return `/${src}`;
  }

  /** macOS: the height of the title bar the window draws over the page, in points. */
  async function titleBarHeight() {
    if (!tauri) return 0;
    try {
      return await tauri.core.invoke("title_bar_height");
    } catch (_) {
      return 0;
    }
  }

  window.muesli = { label, view, send, onChange, shotUrl, titleBarHeight, inApp: Boolean(tauri) };
})();
