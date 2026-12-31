"use strict";
/* NAS Monitor 3.4 core: live data, actions, page changes. READ ONLY for the builder. */
(function () {
  const NM = window.NM, { esc, failed } = NM.kit;
  const T = window.__TAURI__ || {}, invoke = T.core && T.core.invoke;
  const $ = (id) => document.getElementById(id);
  const cache = {}, armed = {}, busy = {}, stamp = {};
  const TWICE = ["container.restart", "container.stop", "pool.scrub", "dataset.snapshot", "update.app", "update.container", "disk.long", "update.all", "app.stop"];
  const ONCE = ["container.start", "job.run", "watchdog.run", "disk.short", "issue.ack", "issue.snooze", "issue.unack", "update.ignore", "update.check", "app.start"];
  let stream = null;

  Object.assign(NM, { ui: {}, after: {}, view: null, prefs: {}, current: "dashboard", logName: null });
  const plain = () => (NM.view && NM.view.agent && NM.view.agent.data) || {};
  NM.data = () => local(plain()); /* local(NM.view.agent.data) */
  NM.live = () => stream || (NM.data().resources || {}).live || {};
  NM.history = () => { const h = (NM.data().resources || {}).history; return Array.isArray(h) ? h : []; };
  NM.connected = () => !!(NM.view && NM.view.agent && NM.view.agent.status === "ok");

  const call = async (cmd, args) => {
    if (!invoke) throw new Error("Open this window from the installed app.");
    return invoke(cmd, args);
  };
  NM.call = call;
  /* log times of the server on the clock of this laptop; the offset comes with NAS Agent 3.0.1 */
  const local = (d) => {
    const o = d && d.system && d.system.utc_offset_s, N = window.NM_NAMES;
    if (typeof o !== "number" || d.localTimes || !N || !N.here) return d;
    d.localTimes = true;
    (Array.isArray(d.activity) ? d.activity : []).forEach((e) => { e.time = N.here(e.time, o); });
    Object.values((d.jobs && d.jobs.watchdog) || {}).forEach((w) => { if (w && / UTC$/.test(String(w.time))) w.time = N.here(w.time, 0); });
    return d;
  };
  NM.localTimes = local;
  const text = (e) => String((e && e.message) || e || "No answer");
  NM.error = (t) => { const e = $("errLine"); e.textContent = t || ""; e.hidden = !t; };
  NM.toast = (title, t) => {
    const d = document.createElement("div");
    d.className = "toast";
    d.innerHTML = `<b>${esc(title)}</b> <span class="lbl">${esc(t || "")}</span>`;
    $("toasts").appendChild(d);
    setTimeout(() => d.remove(), 6000);
  };

  const same = (a, b) => {
    const x = [...a.childNodes], y = [...b.childNodes];
    y.forEach((n, i) => {
      const o = x[i];
      if (!o) { a.appendChild(n); return; }
      if (o.nodeType !== n.nodeType || o.nodeName !== n.nodeName) { o.replaceWith(n); return; }
      if (n.nodeType === 3) { if (o.data !== n.data) o.data = n.data; return; }
      if (n.nodeType !== 1 || o.isEqualNode(n)) return;
      for (const t of [...o.attributes]) if (!n.hasAttribute(t.name)) o.removeAttribute(t.name);
      for (const t of n.attributes) if (o.getAttribute(t.name) !== t.value) o.setAttribute(t.name, t.value);
      same(o, n);
    });
    x.slice(y.length).forEach((o) => o.remove());
  };
  NM.paint = (el, html, key) => {
    if (el.dataset.k !== key || !el.firstChild) { el.dataset.k = key; el.innerHTML = html; return; }
    const t = document.createElement("template");
    t.innerHTML = html;
    same(el, t.content);
  };
  NM.draw = () => {
    const m = $("main"), a = document.activeElement;
    if (NM.shell) { try { NM.shell(); } catch (e) { NM.error("Menu: " + text(e)); } }
    /* a data refresh never wipes a field that is being typed in */
    if (a && m.contains(a) && /^(INPUT|SELECT|TEXTAREA)$/.test(a.tagName)) return;
    const top = m.scrollTop;
    try {
      NM.paint(m, NM.pages[NM.current](), NM.current);
      if (NM.after[NM.current]) NM.after[NM.current](m);
    } catch (e) {
      m.dataset.k = "";
      m.innerHTML = failed("This page could not be shown: " + text(e), { page: NM.current });
    }
    m.scrollTop = top;
  };
  NM.show = (name) => {
    if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
    NM.current = NM.pages[name] ? name : "dashboard";
    NM.draw();
    $("main").scrollTop = 0;
  };

  /* read("apps") returns {loading: true} first, then the answer, then redraws by itself */
  NM.read = (name, arg, again) => {
    const k = name + (arg ? ":" + arg : "");
    if (cache[k] && !again) return cache[k];
    if (busy[k]) return cache[k] || { loading: true };
    busy[k] = true;
    if (!cache[k]) cache[k] = { loading: true };
    call("read_view", { name, arg: arg || null }).then((r) => {
      if (!r || typeof r !== "object") return { error: "No answer" };
      if (r.pending) { busy[k] = false; setTimeout(() => NM.read(name, arg === "again" ? null : arg, true), 4000); return { loading: true }; }
      return r;
    }, (e) => ({ error: text(e) })).then((r) => { cache[k] = r; busy[k] = false; stamp[k] = Date.now(); NM.draw(); });
    return cache[k];
  };

  /* the same, read again by itself when the answer is older than some seconds; the old answer stays on screen meanwhile */
  NM.readEvery = (name, arg, seconds) => {
    const k = name + (arg ? ":" + arg : ""), r = NM.read(name, arg);
    if (!busy[k] && !r.loading && Date.now() - (stamp[k] || 0) > seconds * 1000) NM.read(name, arg, true);
    return r;
  };
  NM.forget = (name) => { if (cache[name] && !busy[name]) { if (cache[name].loading) return; stamp[name] = 0; NM.read(name, null, true); } };
  NM.view1 = async (name) => { try { return await call("read_view", { name, arg: null }); } catch (e) { return null; } };
  /* an action with more than a name: remove, clean up */
  NM.ask = async (action, target, extra) => {
    try { return (await call("action", { action, target, extra: extra || null })) || { ok: false, text: "No answer" }; } catch (e) { return { ok: false, text: text(e) }; }
  };

  NM.save = async (part) => {
    try { NM.prefs = (await call("save_prefs", { prefs: part })) || NM.prefs; return true; } catch (e) { NM.toast("Not saved", text(e)); return false; }
  };
  NM.setKey = async (key) => {
    try { await call("set_agent_key", { key }); return true; } catch (e) { NM.toast("Access code not saved", text(e)); return false; }
  };
  NM.refresh = async () => {
    try { NM.view = await call("refresh"); NM.error(""); } catch (e) { NM.error(text(e)); }
    NM.draw();
  };

  /* restart, stop, scrub and snapshot need a second click within 4 seconds */
  NM.isArmed = (action, target) => !!armed[action + " " + target];
  NM.run = async (action, target, label) => {
    const k = action + " " + target;
    if (action === "log.tail") { NM.logName = target; NM.show("log"); return; }
    if (busy[k] || (!TWICE.includes(action) && !ONCE.includes(action))) return;
    if (TWICE.includes(action) && !armed[k]) {
      armed[k] = setTimeout(() => { delete armed[k]; }, 4000);
      NM.toast("Click again to confirm", label);
      return;
    }
    clearTimeout(armed[k]);
    delete armed[k];
    const follow = NM.begin ? NM.begin(action, target, label) : null;
    if (follow === "busy") return;
    busy[k] = true;
    let r;
    try { r = await call("action", TWICE.includes(action) ? { action, target, extra: { confirm: true } } : { action, target }); } catch (e) { r = { ok: false, text: text(e) }; }
    delete busy[k];
    r = r || { ok: false, text: "No answer" };
    if (follow) { follow(r); return; }
    if (r.ok && r.task) setTimeout(async () => NM.setTasks(await NM.view1("tasks")), 400);
    if (r.ok && /^(update|issue)\./.test(action)) { NM.forget("updates"); NM.refresh(); }
    NM.toast(r.ok ? label + (r.task ? ": started" : ": done") : r.wait || r.busy ? label + ": wait a minute" : label + ": did not work", r.text);
  };

  document.addEventListener("click", (e) => {
    const near = (a) => e.target.closest && e.target.closest("[data-" + a + "]");
    let b;
    if ((b = near("act"))) { if (!b.disabled) NM.run(b.dataset.act, b.dataset.target || "now", b.dataset.label || b.textContent.trim()); return; }
    if ((b = near("ui"))) { if (!b.disabled && NM.ui[b.dataset.ui]) NM.ui[b.dataset.ui](b.dataset.arg, b); return; }
    if ((b = near("reload"))) { NM.read(b.dataset.reload, b.dataset.arg, true); return; }
    if ((b = near("page"))) { e.preventDefault(); NM.show(b.dataset.page); }
  });
  NM.ui.close = () => { $("layer").innerHTML = ""; };
  NM.ui.refresh = () => NM.refresh();
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") NM.ui.close(); });

  NM.start = async () => {
    const win = T.window && T.window.getCurrentWindow ? T.window.getCurrentWindow() : null;
    $("wTray").onclick = () => NM.leave("hide_to_tray");
    $("wMin").onclick = () => (NM.prefs.minToTray ? NM.leave("hide_to_tray") : win && win.minimize());
    $("wMax").onclick = () => (NM.isSmall && NM.isSmall() ? NM.ui.big() : win && win.toggleMaximize());
    $("wClose").onclick = () => (NM.prefs.closeToTray === false ? win && win.close() : NM.leave("hide_to_tray"));
    try {
      NM.prefs = (await call("load_prefs")) || {};
      NM.view = await call("view");
    } catch (e) { NM.error(text(e)); }
    NM.draw();
    if (T.event && T.event.listen) {
      const pull = async () => { try { NM.view = await call("view"); NM.error(""); } catch (e) { NM.error(text(e)); } NM.draw(); };
      T.event.listen("update", pull);
      T.event.listen("laptop", pull);
      T.event.listen("live", (e) => { stream = (e.payload && e.payload.live) || stream; if (NM.setTasks && e.payload) NM.setTasks(e.payload.tasks); if (["dashboard", "network", "performance", "mini"].includes(NM.current)) NM.draw(); });
    }
    if (invoke && (!NM.view || !NM.view.at)) await NM.refresh();
  };
})();
