// Muesli's windows: main, settings, setup and prompt. Each renders the view state the engine
// gives it and sends intents back (see bridge.js). Nothing here decides what Muesli does; the
// only local state is what the user is typing (a new title), and the
// right-click menu on a meeting with its "Delete?" question, and which screenshot is shown large.
(function () {
  const { label, view, send, onChange, inApp, shotUrl } = window.muesli;
  const root = document.getElementById("app");
  const local = { renaming: null, draft: "", term: "", menu: null, confirmDelete: null, shot: null };
  let current = null;

  // ------------------------------------------------------------------------------------------
  // Helpers

  const esc = (s) =>
    String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

  const svg = (body, extra = "") =>
    `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" ${extra}>${body}</svg>`;
  const icons = {
    computer: svg('<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>'),
    gear: svg('<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>'),
    file: svg('<path d="M6 3h9l4 4v14H6z"/><path d="M9 12h7M9 16h5"/>'),
    noBot: svg('<circle cx="9" cy="8" r="3.5"/><path d="M3 20c0-3.3 2.7-6 6-6s6 2.7 6 6"/><path d="M17 6l4 4M21 6l-4 4"/>'),
    record: svg('<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4" fill="currentColor"/>'),
    stop: '<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><rect x="1" y="1" width="10" height="10" rx="2" fill="currentColor"/></svg>',
    x: '<svg aria-hidden="true" viewBox="0 0 8 8" stroke="currentColor" stroke-width="1.5"><path d="M1 1l6 6M7 1L1 7"/></svg>',
    camera: svg('<path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/>'),
    pause: '<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><rect x="2" y="1" width="3" height="10" rx="1" fill="currentColor"/><rect x="7" y="1" width="3" height="10" rx="1" fill="currentColor"/></svg>',
    play: '<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M3 1.5v9l7.5-4.5z" fill="currentColor"/></svg>',
  };

  /** A button that sends `intent` when clicked. */
  function button(text, intent, { kind = "", disabled = false, testid = "" } = {}) {
    return `<button class="btn ${kind}" ${disabled ? "disabled" : ""} ${testid ? `data-testid="${testid}"` : ""}
      data-intent='${esc(JSON.stringify(intent))}'>${esc(text)}</button>`;
  }

  const startOfDay = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const time = (d) => d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

  /** "Today", "Yesterday", a weekday within the week, else "17 Nov". */
  function day(iso, { long = false } = {}) {
    const d = new Date(iso);
    const days = Math.round((startOfDay(new Date()) - startOfDay(d)) / 86400000);
    if (days === 0) return "Today";
    if (days === 1) return "Yesterday";
    if (days > 1 && days < 7) return d.toLocaleDateString(undefined, { weekday: long ? "long" : "short" });
    return d.toLocaleDateString(undefined, { day: "numeric", month: long ? "long" : "short" });
  }

  /** In the list: the time for today, else the day. */
  function when(iso) {
    if (!iso) return "";
    const label = day(iso);
    return label === "Today" ? time(new Date(iso)) : label;
  }

  /** Above a transcript: "Today, 14:30". */
  function date(iso) {
    if (!iso) return "";
    return `${day(iso, { long: true })}, ${time(new Date(iso))}`;
  }

  function duration(minutes) {
    if (minutes == null) return "";
    if (minutes < 60) return `${minutes} min`;
    return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
  }

  /** How long a live meeting has run: "Just started", "12 min so far". */
  const soFar = (iso) => (minutesSince(iso) < 1 ? "Just started" : `${duration(minutesSince(iso))} so far`);

  const minutesSince = (iso) => Math.max(0, Math.round((Date.now() - new Date(iso).getTime()) / 60000));

  const meta = (...parts) => parts.filter(Boolean).map(esc).join(" · ");

  function progress(fraction) {
    if (fraction == null) return `<div class="progress indeterminate"><span></span></div>`;
    return `<div class="progress"><span style="width:${Math.round(fraction * 100)}%"></span></div>`;
  }

  const pct = (fraction) => `${Math.round((fraction ?? 0) * 100)}%`;

  function setSkin(words) {
    if (words && document.documentElement.dataset.skin !== words.skin) document.documentElement.dataset.skin = words.skin;
  }

  const isMac = () => document.documentElement.dataset.skin === "mac";

  /** macOS in the app: the window draws its title over this strip (title bar style Overlay), as
   * tall as macOS draws its title bar (28 pt up to macOS 15, 32 on macOS 26). */
  if (inApp && label !== "prompt") {
    window.muesli.titleBarHeight().then((h) => {
      if (h > 0) document.documentElement.style.setProperty("--titlebar", `${h}px`);
    });
  }
  const titlebar = () => (inApp && isMac() && label !== "prompt" ? `<div class="titlebar" data-tauri-drag-region></div>` : "");

  /** Keeps scroll positions across a re-render. */
  function keepScroll(render) {
    const saved = [...root.querySelectorAll("[data-scroll]")].map((el) => [
      el.dataset.scroll,
      el.scrollTop,
      el.scrollTop + el.clientHeight >= el.scrollHeight - 4,
    ]);
    render();
    for (const [key, top, atBottom] of saved) {
      const el = root.querySelector(`[data-scroll="${key}"]`);
      if (!el) continue;
      el.scrollTop = key === "live" && atBottom ? el.scrollHeight : top;
    }
  }

  // ------------------------------------------------------------------------------------------
  // Main window

  function main(v) {
    const reader = v.reader;
    const rows = [];
    for (const i of v.imports) {
      rows.push(`<li class="row import ${i.failed ? "failed" : ""}" data-testid="import-row">
        <div class="row-top"><span class="title">${esc(i.name)}</span>
          ${i.failed ? button("Dismiss", { type: "dismissImport", id: i.id }, { kind: "small" }) : button("Cancel", { type: "cancelImport", id: i.id }, { kind: "small", disabled: i.cancelling })}</div>
        ${i.running ? `<div class="bar">${progress(i.progress)}${i.progress != null ? `<span class="pct">${pct(i.progress)}</span>` : ""}</div>` : `<div class="sub">${esc(i.status)}</div>`}
      </li>`);
    }
    if (v.live) {
      rows.push(`<li class="row live ${v.live.selected ? "selected" : ""}" data-testid="live-row"
          data-intent='${esc(JSON.stringify({ type: "select", id: v.live.id }))}'>
        <div class="row-top"><span class="title">${esc(v.live.title)}</span><span class="when">Now</span></div>
        <div class="sub"><span class="dot red" aria-hidden="true"></span>${meta(v.live.status, minutesSince(v.live.startedAt) < 1 ? "just started" : duration(minutesSince(v.live.startedAt)))}</div></li>`);
    }
    for (const m of v.meetings) {
      rows.push(`<li class="row ${m.selected ? "selected" : ""}" data-testid="meeting-row"
          data-intent='${esc(JSON.stringify({ type: "select", id: m.id }))}'>
        <div class="row-top"><span class="title">${esc(m.title)}</span><span class="when">${esc(when(m.startedAt))}</span></div>
        <div class="sub">${meta(duration(m.durationMinutes), m.source)}${m.partial ? ' <span class="badge">Partial</span>' : ""}${m.failed ? ' <span class="badge">Failed</span>' : ""}</div></li>`);
    }

    let right = `<div class="empty">${esc(v.emptyText || "Select a transcript")}</div>`;
    if (reader) {
      const renaming = local.renaming === reader.id;
      const heading = renaming
        ? `<form class="rename" data-testid="rename-form"><input name="title" value="${esc(local.draft)}" aria-label="Title" autofocus>
             <button class="btn primary" type="submit">Save</button><button class="btn" type="button" data-local="cancel-rename">Cancel</button></form>`
        : `<h1 data-testid="reader-title">${esc(reader.title)}</h1>`;
      const camera = reader.screenshot
        ? `<button class="btn icon" data-testid="take-screenshot" title="${esc(reader.screenshot.hint)}" aria-label="${esc(reader.screenshot.hint)}"
            ${reader.screenshot.enabled ? "" : "disabled"} data-intent='${esc(JSON.stringify({ type: "takeScreenshot" }))}'>${icons.camera}</button>`
        : "";
      const pause = reader.pause
        ? `<button class="btn" data-testid="${reader.pause.paused ? "resume" : "pause"}"
            data-intent='${esc(JSON.stringify({ type: reader.pause.paused ? "resumeTranscribing" : "pauseTranscribing" }))}'>${reader.pause.paused ? icons.play : icons.pause}${esc(reader.pause.label)}</button>`
        : "";
      const actions = reader.live
        ? `${camera}${pause}<button class="btn primary" data-testid="stop" data-intent='${esc(JSON.stringify({ type: "stopAndSave" }))}'>${icons.stop}Stop and Save</button>`
        : reader.editable && !renaming
          ? `<button class="btn" data-local="rename" data-testid="rename">Rename</button>` + button("Delete", { type: "delete", id: reader.id }, { kind: "danger", testid: "delete" })
          : "";
      // Live: the newest line is still settling, so it is drawn faded (design: "Main window ·
      // transcribing").
      // Screenshots and pauses sit among the lines where the engine says (after the line before them).
      const pausesAt = (n) =>
        reader.pauses
          .filter((x) => x.position === n)
          .map((x) => `<p class="line pause" data-testid="pause-line"><span class="time">${esc(x.time)}</span><em>${esc(x.text)}</em></p>`)
          .join("");
      const shotsAt = (n) => reader.screenshots.filter((x) => x.position === n).map((x) => shotFigure(reader.id, x)).join("") + pausesAt(n);
      const lines = reader.lines.length
        ? shotsAt(0) +
          reader.lines
            .map(
              (l, i, all) =>
                `<p class="line${reader.live && i === all.length - 1 ? " newest" : ""}"><span class="time">${esc(l.time)}</span><span><strong>${esc(l.speaker)}</strong>: ${esc(l.text)}</span></p>${shotsAt(i + 1)}`,
            )
            .join("")
        : `<p class="empty-text">${esc(reader.emptyText || "")}</p>${reader.screenshots.map((x) => shotFigure(reader.id, x)).join("")}${pausesAt(0)}`;
      right = `<header class="reader-head">
          <div class="top">${heading}${actions ? `<div class="actions">${actions}</div>` : ""}</div>
          <div class="meta">
            ${reader.badge ? `<span class="pill live" data-testid="live-badge"><span class="dot"></span>${esc(reader.badge)}</span>` : ""}
            ${reader.captureNote ? `<span class="pill warn" data-testid="capture-note"><span class="dot"></span>${esc(reader.captureNote)}</span>` : ""}
            ${[date(reader.startedAt), reader.live ? soFar(reader.startedAt) : duration(reader.durationMinutes), reader.source, reader.attendees.length ? `With ${reader.attendees.join(", ")}` : ""]
              .filter(Boolean)
              .map((x) => `<span>${esc(x)}</span>`)
              .join("")}
          </div>
          ${
            reader.metadata.length
              ? `<dl class="metadata" data-testid="metadata">${reader.metadata
                  .map(
                    (m) =>
                      `<div class="meta-item"><dt>${esc(m.key)}</dt><dd>${
                        m.link
                          ? `<button class="link" data-testid="metadata-link" title="${esc(m.value)}" data-intent='${esc(JSON.stringify({ type: "openLink", id: reader.id, key: m.key }))}'>${esc(m.value)}</button>`
                          : esc(m.value)
                      }</dd></div>`,
                  )
                  .join("")}</dl>`
              : ""
          }
        </header>
        <article class="transcript" data-scroll="${reader.live ? "live" : "reader"}" data-testid="transcript">${lines}
          ${reader.listening ? `<div class="listening" role="status"><span class="bounce" aria-hidden="true"><span></span><span></span><span></span></span>${esc(reader.listening)}</div>` : ""}</article>`;
    }

    // Both platforms, as in the design: no toolbar; the list header has a Settings gear (the tray
    // menu has Start, Transcribe Audio File… and Settings too).
    const listHead = `<div class="list-head"><h1>Transcripts</h1>
          <button class="btn quiet icon" data-testid="settings" title="Settings… (${esc(v.words.settingsShortcut)})" aria-label="Settings"
            data-intent='${esc(JSON.stringify({ type: "openSettings" }))}'>${icons.gear}</button></div>`;

    keepScroll(() => {
      root.innerHTML = `${titlebar()}<div class="main-window">
        ${v.update ? `<div class="banner info" role="status" data-testid="update-banner"><span class="grow">${esc(v.update.text)}</span>
            ${button("Not now", { type: "dismissUpdate" }, { kind: "small quiet" })}${button("What's new", { type: "openReleaseNotes", version: v.update.version }, { kind: "small" })}${button("Restart", { type: "restartToUpdate" }, { kind: "small primary" })}</div>` : ""}
        ${v.extensionUpdate ? `<div class="banner info" role="status" data-testid="extension-update"><span class="grow">${esc(v.extensionUpdate)}</span>
            ${button("Not now", { type: "dismissExtensionUpdate" }, { kind: "small quiet" })}${button("Update", { type: "connectClaudeDesktop" }, { kind: "small primary" })}</div>` : ""}
        ${v.error ? `<div class="banner" role="alert">${esc(v.error)} ${button("Dismiss", { type: "dismissError" }, { kind: "small" })}</div>` : ""}
        <div class="split">
          <section class="sidebar" aria-label="Transcripts">${listHead}
            <ul class="list" data-scroll="list" data-testid="list">${rows.join("")}</ul></section>
          <main class="reader">${right}</main>
        </div>
        ${!v.transcribing
          ? `<button class="btn primary fab" data-testid="start" ${v.canStart ? "" : "disabled"}
              data-intent='${esc(JSON.stringify({ type: "startTranscribing" }))}'>${icons.record}Start transcribing</button>`
          : ""}
        ${contextMenu(v)}${deleteQuestion(v)}${shotViewer(v)}
        ${v.toast ? `<div class="toast" role="status" data-testid="toast">${v.toast.image ? `<img class="toast-shot" alt="" src="${esc(shotUrl(v.toast.image))}">` : ""}${esc(v.toast.text)}
            ${v.toast.undo ? button("Undo", { type: "undo" }, { kind: "small", testid: "undo" }) : ""}
            ${button("×", { type: "dismissToast" }, { kind: "small quiet" })}</div>` : ""}
      </div>`;
    });
    const input = root.querySelector(".rename input");
    if (input && document.activeElement !== input) {
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
    }
  }

  /** A screenshot among the lines: a thumbnail at its time; a click shows it large. */
  function shotFigure(id, x) {
    return `<figure class="shot" data-testid="shot" data-shot='${esc(JSON.stringify({ id, file: x.file }))}'>
        <span class="time">${esc(x.time)}</span>
        <button class="shot-open" data-local="open-shot" aria-label="Show ${esc(x.label)}">
          <img src="${esc(shotUrl(x.src))}" alt="${esc(x.label)}" width="${x.width}" height="${x.height}" loading="lazy"></button>
      </figure>`;
  }

  /** A screenshot shown large, with Delete (to the Trash, with Undo). */
  function shotViewer(v) {
    const x = local.shot && v.reader?.id === local.shot.id && v.reader.screenshots.find((s) => s.file === local.shot.file);
    if (!x) return "";
    return `<div class="scrim" data-local="close-shot">
        <div class="dialog shot-viewer" role="dialog" aria-modal="true" aria-label="${esc(x.label)}" data-testid="shot-viewer">
          <img src="${esc(shotUrl(x.src))}" alt="${esc(x.label)}">
          <div class="actions"><span class="grow">${esc(x.label)}</span>
            ${x.canDelete ? `<button class="btn danger" data-local="delete-shot" data-testid="delete-shot">Delete Screenshot</button>` : ""}
            <button class="btn" data-local="close-shot" data-testid="close-shot">Close</button></div>
        </div></div>`;
  }

  /** The right-click menu on a finished meeting in the list (Delete…, which asks first), or on a
   * screenshot (Delete Screenshot). */
  function contextMenu(v) {
    if (local.menu?.shot) {
      return `<div class="context-menu" role="menu" data-testid="context-menu" style="left:${local.menu.x}px;top:${local.menu.y}px">
        <button class="item danger" role="menuitem" data-local="delete-shot" data-testid="context-delete-shot">Delete Screenshot</button></div>`;
    }
    if (!local.menu || !v.meetings.some((m) => m.id === local.menu.id)) return "";
    return `<div class="context-menu" role="menu" data-testid="context-menu" style="left:${local.menu.x}px;top:${local.menu.y}px">
        <button class="item danger" role="menuitem" data-local="ask-delete" data-testid="context-delete">Delete…</button></div>`;
  }

  function deleteQuestion(v) {
    const m = local.confirmDelete && v.meetings.find((x) => x.id === local.confirmDelete);
    if (!m) return "";
    return `<div class="scrim" data-local="cancel-delete">
        <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="delete-title" data-testid="confirm-delete">
          <h2 class="dialog-title" id="delete-title">Delete “${esc(m.title)}”?</h2>
          <p>Its transcript files move to the ${esc(v.words.trash)}.</p>
          <div class="actions"><button class="btn" data-local="cancel-delete" data-testid="cancel-delete">Cancel</button>
            <button class="btn danger" data-local="confirm-delete" data-testid="confirm-delete-button" autofocus>Delete</button></div>
        </div></div>`;
  }

  // ------------------------------------------------------------------------------------------
  // Settings

  function pillClass(p) {
    if (p.granted) return "ok";
    if (p.access === "denied") return "warn";
    return "";
  }

  function permissionRows(rows, { tags }) {
    return rows
      .map(
        (p) => `<div class="setting" data-testid="permission-${p.permission}">
          <div class="text"><span class="title">${esc(p.title)}${tags && p.required ? ' <span class="badge">Required</span>' : ""}${p.required ? "" : ' <span class="badge quiet" data-testid="optional">Optional</span>'}</span>
          <span class="sub">${esc(p.detail)}</span></div>
          <div class="controls">
            ${p.access !== "notAsked" || !p.button ? `<span class="pill ${pillClass(p)}"><span class="dot"></span>${esc(p.badge)}</span>` : ""}
            ${
              p.button
                ? button(p.button, p.access === "notAsked" ? { type: "requestPermission", permission: p.permission } : { type: "openPermissionSettings", permission: p.permission })
                : ""
            }
          </div>
        </div>`,
      )
      .join("");
  }

  function languages(l, { reset = false } = {}) {
    const chips = l.chosen
      .map(
        (c) => `<span class="chip" data-testid="chip-${c.code}">${esc(c.name)}
          ${l.canRemove ? `<button class="chip-x" aria-label="Remove ${esc(c.name)}" data-intent='${esc(JSON.stringify({ type: "removeLanguage", code: c.code }))}'>${icons.x}</button>` : ""}</span>`,
      )
      .join("");
    const options = l.available.map((c) => `<option value="${esc(c.code)}">${esc(c.name)}</option>`).join("");
    return `<div class="chips">${chips}
      <select class="add-language" data-testid="add-language" aria-label="Add language"><option value="">+ Add language</option>${options}</select>
      ${reset ? `<span class="reset">${button("Reset", { type: "resetLanguages" }, { kind: "link", disabled: !l.canReset })}</span>` : ""}</div>`;
  }

  // Names and terms Whisper should spell right; AI assistants add to it too.
  function vocabulary(v) {
    const chips = v.terms
      .map(
        (t) => `<span class="chip" data-testid="term">${esc(t)}
          <button class="chip-x" aria-label="Remove ${esc(t)}" data-intent='${esc(JSON.stringify({ type: "removeTerm", term: t }))}'>${icons.x}</button></span>`,
      )
      .join("");
    return `${v.terms.length ? `<div class="chips">${chips}</div>` : ""}
      <form class="add-term" data-testid="add-term"><input type="text" name="term" value="${esc(local.term)}" maxlength="${v.maxLength}"
        placeholder="A name or term" aria-label="Name or term" autocomplete="off" spellcheck="false">
        <button class="btn" type="submit">Add</button></form>
      ${v.error ? `<span class="error-text" role="alert">${esc(v.error)}</span>` : ""}`;
  }

  /** Settings > Transcription: what Muesli has loaded, one plain line per feature. */
  function model(m) {
    const rows = m.features
      .map(
        (f) => `<div class="setting feature" data-testid="feature-${esc(f.id)}" ${f.id === "speech" ? `title="${esc(m.about)}"` : ""}>
        <div class="text"><span class="title">${esc(f.title)}</span><span class="sub">${esc(f.detail)}</span>
          ${f.progress != null ? progress(f.progress) : ""}
          ${f.id === "speech" && m.error ? `<div class="error-text">${esc(m.error)}${m.url ? `<br><code>${esc(m.url)}</code>` : ""}</div>` : ""}</div>
        <div class="controls"><span class="pill ${esc(f.tone)}"><span class="dot"></span>${esc(f.status)}</span>
          ${f.action ? button(f.action, { type: "downloadModelAgain" }, { testid: `retry-${f.id}` }) : ""}</div>
      </div>`,
      )
      .join("");
    return `<div class="features" data-testid="model">${rows}</div>`;
  }

  /** Settings > Updates: the check and the automatic check (release builds). */
  function updates(u) {
    if (!u.available) return "";
    const status = u.status
      ? `<span class="pill ${esc(u.tone)}" data-testid="update-status"><span class="dot"></span>${esc(u.status)}</span>`
      : "";
    return `<div class="setting"><div class="text"><span class="title">Updates</span>
        ${status}
        ${u.progress != null ? progress(u.progress) : ""}
        ${u.restartHint ? `<span class="sub">${esc(u.restartHint)}</span>` : ""}
        <span class="sub" data-testid="last-checked">${u.lastChecked ? `Last checked: ${esc(date(u.lastChecked))}` : "Not checked yet"}</span></div>
        <div class="controls">${u.restart ? button("Restart", { type: "restartToUpdate" }, { kind: "primary", disabled: !u.canRestart, testid: "update-restart" }) : ""}${button(u.checkLabel, { type: "checkForUpdates" }, { disabled: !u.canCheck, testid: "check-updates" })}</div></div>
      <label class="setting"><div class="text"><span class="title">Check for updates automatically</span><span class="sub">Once a day, from GitHub. Only your IP address is seen there.</span></div>
        <input type="checkbox" role="switch" data-testid="auto-update" ${u.autoCheck ? "checked" : ""}
          data-toggle='${esc(JSON.stringify({ type: "setAutoUpdateCheck" }))}'></label>`;
  }

  /** The foot of Settings: which Muesli this is, and what changed in it. */
  function versionFooter(u) {
    return `<footer class="version-footer" data-testid="version">Muesli <span class="version-number" data-testid="version-number">${esc(u.version)}</span>
      · ${button("What's new", { type: "openReleaseNotes", version: u.version }, { kind: "link" })}</footer>`;
  }

  /** Screenshots. Settings: a switch for screenshots at all and, while on, one for every new slide
   * and the keys. Setup: the three choices as cards, and (macOS) the Screen Recording row while
   * they are on; Settings has that row under Permissions. */
  function screenshots(s, { setup = false } = {}) {
    if (!setup) return screenshotSwitches(s);
    const choices = s.choices
      .map(
        (c) => `<label class="choice ${c.selected ? "on" : ""}" data-testid="screenshots-${esc(c.value)}">
          <input type="radio" name="screenshots" value="${esc(c.value)}" ${c.selected ? "checked" : ""}
            data-choose='${esc(JSON.stringify({ type: "setScreenshotMode", mode: c.value }))}'>
          <span class="text"><span class="title">${esc(c.title)}</span>${c.detail ? `<span class="sub">${esc(c.detail)}</span>` : ""}</span></label>`,
      )
      .join("");
    return `<div class="setting stack" role="radiogroup" aria-label="Screenshots">${choices}</div>
      ${s.permission ? permissionRows([s.permission], { tags: true }) : ""}
      ${s.note ? `<p class="hint" data-testid="screenshots-note">${esc(s.note)}</p>` : ""}
      <p class="hint">${esc(s.privacy)}</p>`;
  }

  function screenshotSwitches(s) {
    const on = s.mode !== "off";
    const row = (text, testid, checked, intent) => `<label class="setting"><div class="text"><span class="title">${esc(text.title)}</span><span class="sub">${esc(text.detail)}</span></div>
        <input type="checkbox" role="switch" data-testid="${testid}" ${checked ? "checked" : ""}
          data-toggle='${esc(JSON.stringify({ type: intent }))}'></label>`;
    const keys = s.shortcuts.map((k) => `<option value="${esc(k.value)}" ${k.selected ? "selected" : ""}>${esc(k.title)}</option>`).join("");
    return `${row(s.switch, "screenshots-on", on, "setScreenshotsOn")}
      ${on ? row(s.automatic, "screenshots-automatic", s.mode === "automatic", "setAutomaticScreenshots") : ""}
      ${on ? `<label class="setting"><div class="text"><span class="title">Keyboard shortcut</span><span class="sub">Takes a screenshot while Muesli transcribes, from any app</span></div>
        <select class="screenshot-keys" data-testid="screenshot-keys" aria-label="Keyboard shortcut">${keys}</select></label>` : ""}
      ${s.note ? `<p class="hint" data-testid="screenshots-note">${esc(s.note)}</p>` : ""}
      <p class="hint">${esc(s.privacy)}</p>`;
  }

  /** The "Let AI assistants use Muesli" switch, with what it means for privacy. */
  function assistantsSwitch(a) {
    return `<label class="setting"><div class="text"><span class="title">Let AI assistants use Muesli</span><span class="sub">${esc(a.privacy)}</span></div>
          <input type="checkbox" role="switch" data-testid="assistants" ${a.enabled ? "checked" : ""}
            data-toggle='${esc(JSON.stringify({ type: "setAssistantsEnabled" }))}'></label>`;
  }

  /** Claude Desktop (when installed) and the other apps, for Settings and setup. Setup shows the
   * other apps only when Claude Desktop is not there (`others: false` hides them). */
  function assistantsBlock(a, { others = true } = {}) {
    if (!a.enabled) return "";
    const c = a.claudeDesktop;
    const claude = c
      ? `<div class="setting" data-testid="claude-desktop"><div class="text"><span class="title">Claude Desktop</span>${c.detail ? `<span class="sub" data-testid="claude-detail">${esc(c.detail)}</span>` : ""}</div>
         <div class="controls"><span class="pill ${esc(c.tone)}" data-testid="claude-status"><span class="dot"></span>${esc(c.status)}</span>
         ${c.button ? button(c.button, { type: "connectClaudeDesktop" }, { kind: "primary", testid: "claude-connect" }) : ""}
         ${c.canDisconnect ? button("Disconnect", { type: "disconnectClaudeDesktop" }, { testid: "claude-disconnect" }) : ""}</div></div>`
      : "";
    if (!others) return claude;
    const tabs = a.assistants
      .map((x) => `<button role="tab" aria-selected="${x.selected}" class="seg ${x.selected ? "on" : ""}" data-intent='${esc(JSON.stringify({ type: "pickAssistant", name: x.name }))}'>${esc(x.name)}</button>`)
      .join("");
    const command = a.command
      ? `<div class="command"><pre data-testid="command">${esc(a.command)}</pre><button class="btn" data-local="copy">Copy</button></div>`
      : `<span class="sub">muesli-mcp is not next to the app in this build.</span>`;
    const configFile = a.canAddToClaudeConfig
      ? `<div class="row-between"><span class="sub">Claude Desktop blocked by your organisation?</span>${button("Add to Claude's config file", { type: "addToClaudeConfig" })}</div>`
      : "";
    return `${claude}
      <div class="setting stack" data-testid="other-apps"><span class="title">Other apps</span>
        <div class="segmented" role="tablist" aria-label="Assistant">${tabs}</div>
        <span class="sub">${esc(a.instructions)}</span>
        ${command}
        ${configFile}
      </div>`;
  }

  /** Settings > Terminal: the switch, the install row and the shell snippets (REQUIREMENTS T3 to T5). */
  function terminal(t) {
    const sw = `<label class="setting"><div class="text"><span class="title">${esc(t.switch.title)}</span><span class="sub">${esc(t.switch.detail)}</span></div>
          <input type="checkbox" role="switch" data-testid="terminal-control" ${t.enabled ? "checked" : ""}
            data-toggle='${esc(JSON.stringify({ type: "setTerminalControl" }))}'></label>`;
    const i = t.install;
    const install = i
      ? `<div class="setting" data-testid="terminal-install"><div class="text"><span class="title">The muesli command</span><span class="sub">${esc(i.detail)}</span>
           ${i.error ? `<span class="sub" data-testid="terminal-error">${esc(i.error)}</span>` : ""}</div>
         <div class="controls"><span class="pill ${esc(i.tone)}" data-testid="terminal-status"><span class="dot"></span>${esc(i.status)}</span>
         ${i.canInstall ? button("Install", { type: "installCli" }, { kind: "primary", testid: "terminal-install-button" }) : ""}
         ${i.canRemove ? button("Remove", { type: "removeCli" }, { testid: "terminal-remove-button" }) : ""}</div></div>
         ${i.hint ? `<div class="setting stack" data-testid="terminal-hint"><span class="sub">Add this line to your shell's startup file so a new terminal finds it:</span>
           <div class="command"><pre>${esc(i.hint)}</pre><button class="btn" data-local="copy-snippet" data-copy="${esc(i.hint)}">Copy</button></div></div>` : ""}`
      : `<div class="setting"><div class="text"><span class="sub" data-testid="terminal-install">The muesli command is not part of this build.</span></div></div>`;
    const shown = t.snippets.find((x) => x.selected);
    const snippets = shown
      ? `<div class="setting stack" data-testid="terminal-snippets"><span class="title">Without installing</span>
           <div class="segmented" role="tablist" aria-label="Shell">${t.snippets
             .map((x) => `<button role="tab" aria-selected="${x.selected}" class="seg ${x.selected ? "on" : ""}" data-testid="shell-${esc(x.shell)}" data-intent='${esc(JSON.stringify({ type: "pickShell", name: x.shell }))}'>${esc(x.shell)}</button>`)
             .join("")}</div>
           <span class="sub">Put these lines in <code>${esc(shown.file)}</code>: an alias to the command inside Muesli, and its completions.</span>
           <div class="command" data-testid="snippet-${esc(shown.shell)}"><pre>${esc(shown.text)}</pre><button class="btn" data-local="copy-snippet" data-copy="${esc(shown.text)}">Copy</button></div>
         </div>`
      : "";
    return `${install}${sw}${snippets}`;
  }

  function settings(v) {
    const a = v.assistants;
    const assistants = assistantsBlock(a);
    root.innerHTML = `${titlebar()}<div class="settings" data-scroll="settings">
      <h2>General</h2>
      <section class="card">
        <div class="setting"><div class="text"><span class="title">Transcripts folder</span><span class="sub path" data-testid="folder">${esc(v.transcriptsFolder)}</span></div>
          <div class="controls">
            ${button(`Show in ${v.words.fileManager}`, { type: "showInFileManager", id: null })}
            ${button("Change…", { type: "chooseTranscriptsFolder" }, { disabled: v.transcriptsFolderLocked })}
          </div></div>
        <label class="setting"><div class="text"><span class="title">${esc(v.words.startAtLogin)}</span><span class="sub">So Muesli is there when a meeting starts</span></div>
          <input type="checkbox" role="switch" data-testid="login" ${v.startAtLogin ? "checked" : ""}
            data-toggle='${esc(JSON.stringify({ type: "setStartAtLogin" }))}'></label>
      </section>
      <h2>AI assistants</h2>
      <section class="card">
        ${assistantsSwitch(a)}
        ${assistants}
      </section>
      <h2>Screenshots</h2>
      <section class="card" data-testid="settings-screenshots">${screenshots(v.screenshots)}</section>
      <h2>Vocabulary</h2>
      <section class="card"><div class="setting stack">
        <span class="sub">Names and terms Muesli should spell right. AI assistants can add to it when you correct them.</span>
        ${vocabulary(v.vocabulary)}
      </div></section>
      <h2>Languages</h2>
      <section class="card"><div class="setting stack">
        <span class="sub">Spoken in your meetings. For each stretch of speech Muesli picks the most likely one; fewer languages, fewer mistakes.</span>
        ${languages(v.languages, { reset: true })}
      </div></section>
      <h2>Terminal</h2>
      <section class="card" data-testid="settings-terminal">${terminal(v.terminal)}</section>
      <h2>Permissions</h2>
      <section class="card">${permissionRows(v.permissions, { tags: false })}</section>
      <h2>Transcription</h2>
      <section class="card" aria-label="Transcription">${model(v.model)}</section>
      ${v.updates.available ? `<h2>Updates</h2><section class="card">${updates(v.updates)}</section>` : ""}
      ${versionFooter(v.updates)}
    </div>`;
  }

  // ------------------------------------------------------------------------------------------
  // Setup

  const promiseIcons = [icons.computer, icons.file, icons.noBot];

  function setup(v) {
    const last = v.finish;
    const counter = v.counter;
    const m = v.model;
    let body = "";
    if (v.step === 0) {
      body = `<ul class="promises">${v.promises
        .map(
          (p, i) => `<li><span class="icon">${promiseIcons[i] || icons.computer}</span>
            <span class="text"><span class="title">${esc(p)}</span>${v.promiseDetails?.[i] ? `<span class="sub">${esc(v.promiseDetails[i])}</span>` : ""}</span></li>`,
        )
        .join("")}</ul>`;
    } else if (v.step === 1) {
      body = languages(v.languages);
    } else if (v.step === 2) {
      body = `<section class="card">${permissionRows(v.permissions, { tags: true })}</section>${
        v.permissionsNote
          ? `<p class="hint">${esc(v.permissionsNote)} ${button("Open privacy settings", { type: "openPermissionSettings", permission: "microphone" }, { kind: "link" })}</p>`
          : ""
      }`;
    } else if (v.screenshots) {
      body = `<section class="card" data-testid="setup-screenshots">${screenshots(v.screenshots, { setup: true })}</section>`;
    } else if (v.assistants) {
      const a = v.assistants;
      body = `<section class="card" data-testid="setup-assistants">${assistantsSwitch(a)}${assistantsBlock(a, { others: !a.claudeDesktop })}</section>${
        a.enabled && v.claudeDesktopMissing ? `<p class="hint">${esc(v.claudeDesktopMissing)}</p>` : ""
      }`;
    } else {
      const model = m
        ? `<div class="model-card" data-testid="setup-model"><div class="row-between"><span>${esc(m.title)}${m.progress != null ? " · downloading" : m.text === "Ready" ? " · ready" : ""}</span>
            <span class="sub">${esc(m.progress != null ? pct(m.progress) : m.text)}</span></div>
            <div class="progress thick"><span style="width:${m.progress != null ? Math.round(m.progress * 100) : m.text === "Ready" ? 100 : 0}%"></span></div></div>`
        : "";
      body = `<div class="stack">${model}${v.notice ? `<p class="hint">${esc(v.notice)}</p>` : ""}</div>`;
    }
    if (v.hint) body += `<p class="hint">${esc(v.hint)}</p>`;
    const footerModel =
      m && !last
        ? `<div class="footer-model" data-testid="setup-model">${m.progress != null ? progress(m.progress) : ""}<span>${
            m.progress != null ? `Speech model downloading in the background · ${pct(m.progress)}` : `${esc(m.title)} · ${esc(m.text)}`
          }</span></div>`
        : "";
    const primary = v.finish ? { type: "finishSetup" } : { type: "setupNext" };
    root.innerHTML = `${titlebar()}<div class="setup step-${v.step}">
      <div class="setup-body">
        <div class="setup-top"><span class="mark-tile"><img alt="" src="brand/mark.svg"></span><span class="counter">${esc(counter)}</span></div>
        <div class="setup-head">
          <h1 data-testid="setup-title">${esc(v.title)}</h1>
          ${v.subtitle ? `<p class="subtitle">${esc(v.subtitle)}</p>` : ""}
        </div>
        ${body}
      </div>
      <footer>
        <div class="left">${footerModel}</div>
        <div class="buttons">
          ${v.canSkip ? button("Skip for now", { type: "setupNext" }, { kind: "big quiet", testid: "setup-skip" }) : ""}
          ${v.canGoBack ? button("Back", { type: "setupBack" }, { kind: "big" }) : ""}
          ${button(v.primary, primary, { kind: "primary big", disabled: !v.primaryEnabled, testid: "setup-primary" })}
        </div>
      </footer>
    </div>`;
  }

  // ------------------------------------------------------------------------------------------
  // Prompt

  function prompt(v) {
    if (!v) {
      root.innerHTML = "";
      return;
    }
    root.innerHTML = `<div class="prompt" data-testid="prompt">
      <div class="body"><span class="mark-tile"><img alt="" src="brand/mark.svg"></span>
      <div class="grow"><div class="title">${esc(v.title)}</div><div class="sub">${esc(v.body)}</div></div></div>
      <div class="buttons">${button(v.decline, { type: "answerPrompt", accept: false })}${button(v.accept, { type: "answerPrompt", accept: true }, { kind: "primary" })}</div>
    </div>`;
  }

  // ------------------------------------------------------------------------------------------

  // Every re-render keeps the scroll position (the main window does it itself, for its lists).
  const renderers = Object.fromEntries(
    Object.entries({ main, settings, setup, prompt }).map(([name, fn]) => [name, name === "main" ? fn : (v) => keepScroll(() => fn(v))]),
  );

  // Re-rendering replaces the page. Under a pressed mouse button that loses the click, and an
  // open drop-down closes, so a render waits for the button to come up or the drop-down to close.
  // A view that did not change is not rendered at all, and one request runs at a time.
  let rendered = null; // the JSON of the view on screen
  let waiting = null; // a newer view held back while busy
  let fetching = false;
  let fetchAgain = false;
  let pressed = false;
  const busy = () => pressed || document.activeElement?.tagName === "SELECT";

  function render(v) {
    current = v;
    setSkin(v?.words);
    document.body.className = `window-${label}`;
    renderers[label]?.(v);
  }

  function show(v) {
    const json = JSON.stringify(v);
    if (json === rendered) {
      waiting = null;
      return;
    }
    if (busy()) {
      waiting = v;
      return;
    }
    waiting = null;
    rendered = json;
    render(v);
  }

  /** Renders a view that waited, once nothing is held any more (after the click has landed). */
  function release() {
    setTimeout(() => {
      if (waiting && !busy()) show(waiting);
    }, 0);
  }

  async function refresh() {
    if (fetching) {
      fetchAgain = true;
      return;
    }
    fetching = true;
    try {
      do {
        fetchAgain = false;
        show(await view());
      } while (fetchAgain);
    } finally {
      fetching = false;
    }
  }

  // A press on the window's drag strip starts a native window drag, which swallows the release:
  // it never counts as a press (review N6).
  document.addEventListener("pointerdown", (e) => (pressed = !e.target.closest?.("[data-tauri-drag-region]")), true);
  // A move with no button down: any press is over (its release got lost), and a drop-down's list
  // is closed (while it is open the page gets no moves), so a held view can show.
  document.addEventListener("pointermove", (e) => {
    if (e.buttons !== 0) return;
    const select = document.activeElement?.tagName === "SELECT" ? document.activeElement : null;
    if (!pressed && !select) return;
    pressed = false;
    if (select && waiting) select.blur();
    release();
  }, true);
  // Escape closes a drop-down's list but keeps its focus: let go of it.
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && document.activeElement?.tagName === "SELECT") {
      document.activeElement.blur();
      release();
    }
  }, true);
  for (const type of ["pointerup", "pointercancel"]) {
    document.addEventListener(type, () => {
      pressed = false;
      release();
    }, true);
  }
  window.addEventListener("blur", () => {
    pressed = false;
    release();
  });
  document.addEventListener("focusout", release, true);

  root.addEventListener("click", (event) => {
    const localAction = event.target.closest("[data-local]");
    // A click inside the question's box (not on its buttons) leaves it open.
    if (localAction?.dataset.local === "cancel-delete" && localAction.classList.contains("scrim") && event.target.closest(".dialog")) return;
    if (local.menu && !localAction) {
      local.menu = null;
      renderers[label]?.(current);
      return;
    }
    if (localAction) {
      const action = localAction.dataset.local;
      const menuId = local.menu?.id;
      const menuShot = local.menu?.shot;
      local.menu = null;
      if (action === "ask-delete") {
        local.confirmDelete = menuId;
      } else if (action === "cancel-delete") {
        local.confirmDelete = null;
      } else if (action === "confirm-delete") {
        const id = local.confirmDelete;
        local.confirmDelete = null;
        if (id) send({ type: "delete", id });
      } else if (action === "rename") {
        local.renaming = current.reader.id;
        local.draft = current.reader.title;
      } else if (action === "cancel-rename") {
        local.renaming = null;
      } else if (action === "open-shot") {
        local.shot = JSON.parse(localAction.closest("[data-shot]").dataset.shot);
      } else if (action === "close-shot") {
        // A click inside the viewer (not on its buttons) leaves it open.
        if (localAction.classList.contains("scrim") && event.target.closest(".dialog")) return;
        local.shot = null;
      } else if (action === "delete-shot") {
        const shot = menuShot || local.shot;
        local.shot = null;
        if (shot) send({ type: "deleteScreenshot", id: shot.id, file: shot.file });
      } else if (action === "copy-snippet") {
        navigator.clipboard?.writeText(localAction.dataset.copy);
        localAction.textContent = "Copied";
        return;
      } else if (action === "copy") {
        navigator.clipboard?.writeText(current.assistants.command);
        localAction.textContent = "Copied";
        return;
      }
      renderers[label]?.(current);
      return;
    }
    const target = event.target.closest("[data-intent]");
    if (!target || target.disabled) return;
    event.preventDefault();
    send(JSON.parse(target.dataset.intent));
  });

  root.addEventListener("input", (event) => {
    if (event.target.matches(".rename input")) local.draft = event.target.value;
    if (event.target.matches(".add-term input")) local.term = event.target.value;
  });

  root.addEventListener("submit", (event) => {
    if (event.target.matches(".add-term")) {
      event.preventDefault();
      const term = local.term.trim();
      local.term = "";
      if (term) send({ type: "addTerm", term });
      renderers[label]?.(current);
      return;
    }
    if (!event.target.matches(".rename")) return;
    event.preventDefault();
    const title = local.draft.trim();
    const id = local.renaming;
    local.renaming = null;
    if (title) send({ type: "rename", id, title });
    renderers[label]?.(current);
  });

  // ⌘, (Mac) or Ctrl+, (Windows) opens Settings from the main window.
  document.addEventListener("keydown", (event) => {
    const mac = isMac();
    const modifier = mac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
    if (label === "main" && modifier && !event.altKey && event.key === ",") {
      event.preventDefault();
      send({ type: "openSettings" });
    }
  });

  root.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && local.renaming) {
      local.renaming = null;
      renderers[label]?.(current);
    }
  });

  // Right-click does nothing anywhere in Muesli (no browser menu), except on a finished meeting
  // in the main window's list: a menu with Delete…, which asks before deleting.
  document.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const row = label === "main" ? event.target.closest('[data-testid="meeting-row"]') : null;
    const id = row ? JSON.parse(row.dataset.intent).id : null;
    const figure = label === "main" ? event.target.closest("[data-shot]") : null;
    const shot = figure ? JSON.parse(figure.dataset.shot) : null;
    const at = { x: Math.min(event.clientX, innerWidth - 176), y: Math.min(event.clientY, innerHeight - 48) };
    local.menu = id ? { id, ...at } : shot ? { shot, ...at } : null;
    if (current && (id || shot || label === "main")) renderers[label]?.(current);
  });

  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !(local.menu || local.confirmDelete || local.shot)) return;
    local.menu = null;
    local.confirmDelete = null;
    local.shot = null;
    renderers[label]?.(current);
  });

  root.addEventListener("change", (event) => {
    const t = event.target;
    if (t.dataset.toggle) send({ ...JSON.parse(t.dataset.toggle), on: t.checked });
    if (t.dataset.choose && t.checked) send(JSON.parse(t.dataset.choose));
    if (t.matches(".screenshot-keys")) {
      t.blur();
      send({ type: "setScreenshotShortcut", keys: t.value });
    }
    if (t.matches(".add-language") && t.value) {
      t.blur(); // chosen: the page may render again
      send({ type: "addLanguage", code: t.value });
    }
  });

  // Permissions switched on in the system settings show up when the window comes back.
  window.addEventListener("focus", refresh);
  onChange(refresh);
  refresh();
})();
