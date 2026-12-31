"use strict";
/* Test of every page.
   node tests/pages_test.js core        the shared core
   node tests/pages_test.js dashboard   one screen
   node tests/pages_test.js done        every screen ticked in PROGRESS.md */
const { JSDOM } = require("jsdom");
const fs = require("fs");
const path = require("path");
const root = path.join(__dirname, "..");
const ui = path.join(root, "ui");
const T = 2 ** 40, G = 2 ** 30, M = 2 ** 20, now = Math.floor(Date.now() / 1000);
const EVIL = 'bad<img src=x onerror="window.HACKED=1">';
let pass = 0, fail = 0;
const ok = (c, t) => { if (c) { pass++; console.log("  OK " + t); } else { fail++; console.log("  FAIL " + t); } };

const live = { t: now, cpu: 37, cores: [30, 44], load: [1.25, 1.1, 0.9], mem: { total: 32 * G, used: 11.5 * G, arc: 6.5 * G, free: 14 * G, swap_used: 0 }, net: { rx: 2.5 * M, tx: 0.5 * M }, disk: { read: 2 * M, write: M }, temp: 47, gpu: { name: "GPU", util: 12, util_now: 3, mem_used: 2 * G, mem_total: 8 * G, temp: 52 } };
const history = Array.from({ length: 60 }, (_, i) => ({ t: now - (60 - i) * 60, cpu: 30 + i % 7, mem: 40, arc: 20, rx: M + i * 1e4, tx: 1e5 + i * 1e3, dr: 1e5, dw: 1e5, temp: 45 + i % 3, gpu: i % 9 }));
const box = (name, state, x) => Object.assign({ name, id: "abc" + name.length, image: "repo/" + name.slice(0, 12).replace(/[^a-z0-9]/g, "") + ":1.2", state, status: state === "running" ? "Up 3 hours" : "Exited (1) 2 hours ago", ports: state === "running" ? ["8088"] : [], tier: "Tier 1", project: "demo", restarts: 3, started: "2026-12-20T10:00:00Z", exit: state === "running" ? null : 1, health: state === "running" ? "healthy" : null, cpu: state === "running" ? 2.5 : null, mem: state === "running" ? 420 * M : null }, x);
const up = () => ({
  at: now * 1000, unreachable: false, slow: false, notes: [],
  agent: { status: "ok", data: {
    agent: "2.2.0", time: now,
    system: { hostname: "nas-under-test", kernel: "6.12", version: "25.04", model: "CPU", cores: 8, physmem: 32 * G, uptime_s: 93600, timezone: "UTC", system_product: null, boot_time: now - 93600 },
    alerts: [], resources: { live, history, history_step_s: 60 },
    storage: {
      pools: [{ name: "tank1", size: 8 * T, alloc: 5.5 * T, free: 2.5 * T, frag: 12, cap: 69, health: "ONLINE", scan: { text: "scrub repaired 0B", kind: "scrub", running: false, errors: 0, finished: now - 5 * 86400 }, errors: "No known data errors", status_text: "", devices: [] },
        { name: "boot-pool", size: 220 * G, alloc: 3 * G, free: 217 * G, frag: 1, cap: 1, health: "ONLINE", scan: { text: "none requested", kind: "", running: false, errors: null, finished: null }, errors: "", status_text: "", devices: [] }],
      datasets: [{ name: "tank1/photos", used: 3.5 * T, avail: 2 * T, refer: T, quota: null, ratio: "1.00x", mount: "/mnt/tank1/photos", snapshots: { count: 14, newest: now - 3600, newest_name: "auto-1", oldest: now - 9e5, used: 5 * G } }, { name: "tank1/apps", used: 1.5 * T, avail: 2 * T, refer: T, quota: null, ratio: "1.10x", mount: "/mnt/tank1/apps", snapshots: { count: 0 } }],
      disks: [{ name: "sda", size: 4 * T, model: "TESTDISK 4000", serial: "SER1", bus: "sata", kind: "HDD", pool: "tank1", smart: "passed", temp: 38, power_on_hours: 12345, reallocated: 0, wear_percent: null }, { name: "sdb", size: 4 * T, model: "TESTDISK 4000", serial: "SER2", bus: "sata", kind: "HDD", pool: "tank1", smart: "standby" }, { name: "nvme0n1", size: T, model: "", serial: "SER3", bus: "nvme", kind: "SSD", pool: "", smart: "failed", temp: 61, power_on_hours: 800, reallocated: null, wear_percent: 7 }],
      snapshot_total: 14 },
    containers: [box("crawl4ai", "exited"), box("searxng", "running"), box("immich-server", "running", { health: "unhealthy" }), box(EVIL, "running")],
    jobs: { cron: [{ id: 3, description: "Doctor check", command: "x", user: "root", enabled: true, schedule: "*/15 * * * *" }, { id: 12, description: "Nightly copy", command: "y", user: "root", enabled: false, schedule: "0 2 * * *" }], snapshot_tasks: [{ id: 1, dataset: "tank1/photos", recursive: true, lifetime: "2 week(s)", enabled: true, schedule: "0 0 * * *", state: "FINISHED" }], scrub_tasks: [{ id: 1, pool: "tank1", enabled: true, threshold_days: 35, schedule: "0 0 * * 7" }], cloud_sync: [], replication: [], watchdog: { containers: { time: "2026-12-22 13:00 UTC", ok: true, text: "All containers running" } }, boot_order: { last_start: "", last_end: "", result: "" }, night_jobs: { age_hours: 7.5 } },
    activity: [{ time: "2026-12-22 11:30", text: "Doctor checks passed", source: "Health log" }, { time: "2026-12-22 10:04", source: "NAS Monitor action", action: "container.restart", target: "searxng", ok: true, text: "Restart of searxng finished" }, { time: "2026-12-21 09:00", text: "Note " + EVIL, source: "Health log" }],
    ages: {} } },
  issues: [{ id: "container:crawl4ai", level: "fail", title: "Crawl4ai has stopped", cause: "Exit code 1, for 25 min", source: "Docker", since: now - 1500, last_good: now - 2400, actions: [{ action: "container.start", target: "crawl4ai", label: "Start crawl4ai" }, { action: "log.tail", target: "crawl4ai", label: "Show log" }], commands: [{ label: "Read its log", cmd: "sudo docker logs --tail 60 crawl4ai" }] }, { id: "x", level: "warn", title: EVIL, cause: "", source: "Agent", since: now - 60, last_good: null, actions: [], commands: [] }],
  faults: [{ key: "container:crawl4ai", title: "Crawl4ai has stopped", group: "Docker", level: "fail", detail: "Exit code 1", first_seen: now * 1000, noticed: true, last_notice: null }],
  jobs: [{ id: 3, description: "Doctor check", runnable: true }, { id: 12, description: "Nightly copy", runnable: false }],
  laptop: [{ key: "claude-app", title: "Claude desktop app", level: "fail", detail: "Not running" }, { key: "share", title: "Share drive", level: "ok", detail: "Reachable" }],
});
const down = () => ({ at: now * 1000, unreachable: true, slow: false, notes: [], agent: { status: "down", error: "NAS Agent answered HTTP 500" }, issues: null, jobs: null, faults: [], laptop: null });
const half = () => { const v = up(), d = v.agent.data; d.storage = { error: "x" }; d.jobs = { cron: { error: "x" }, watchdog: {} }; d.resources = { live: {}, history: [] }; d.containers = { error: "x" }; d.activity = []; d.system = { hostname: "nas-under-test" }; v.issues = []; v.faults = []; v.jobs = null; return v; };
const VIEWS = {
  apps: { truenas: [{ name: "jellyfin", state: "RUNNING", version: "1.4.7", upgrade: true }, { name: "vaultwarden", state: "RUNNING", version: "2.0.1", upgrade: false }], compose: { demo: [{ name: "searxng", state: "running" }] } },
  history: { alerts: [{ at: "22/12 11:39", source: "Doctor", text: "Crawl4ai port refused" }], actions: ["2026-12-22 10:04 | container.restart searxng | OK | restarted"] },
  lostspace: { df: [{ type: "Images", count: 61, active: 40, size: 48e9, reclaimable: 9.4e9 }, { type: "Build Cache", count: 212, active: 0, size: 6.1e9, reclaimable: 6.1e9 }], dangling_images: [{ id: "a1", repo: null, size: 1e9 }], volumes: ["old_volume_7"], folders: [{ path: "/mnt/tank1/apps/leftover-app", size: 2e9 }], commands: [{ label: "Clear the build cache", cmd: "sudo docker builder prune -f" }] },
  library: { folders: [{ folder: "Notes", on_disk: 10, indexed: 9, percent: 90 }], passages: 100, files: 9, updated: now },
  logtail: { ok: true, name: "searxng", text: "line one\nline two " + EVIL },
};
const PREFS = { agent: "http://192.168.1.10:30580", pollMinutes: 1, notifications: true, noticeAfterMin: 10, repeatHours: 6, summaryAt: "08:30", closeToTray: true, atlasCheck: false, ui: {} };
const wait = (ms) => new Promise((r) => setTimeout(r, ms || 15));

async function open(view, only) {
  const html = fs.readFileSync(path.join(ui, "index.html"), "utf8");
  const names = [...html.matchAll(/<script src="([^"]+)"><\/script>/g)].map((m) => m[1]);
  const dom = new JSDOM(html.replace(/<script[^>]*><\/script>/g, ""), { runScripts: "outside-only", url: "http://localhost/", pretendToBeVisual: true });
  const w = dom.window, calls = [], on = {};
  w.matchMedia = () => ({ matches: true, addEventListener() {} });
  const state = { view, fail: null };
  w.__TAURI__ = {
    core: { invoke: async (cmd, a) => {
      calls.push([cmd, a]);
      if (state.fail === cmd) throw new Error("test failure");
      if (cmd === "view" || cmd === "refresh") return JSON.parse(JSON.stringify(state.view));
      if (cmd === "load_prefs") return JSON.parse(JSON.stringify(PREFS));
      if (cmd === "save_prefs") return Object.assign({}, PREFS, a.prefs);
      if (cmd === "read_view") return JSON.parse(JSON.stringify(VIEWS[a.name] || { ok: false, error: "unknown view" }));
      if (cmd === "action") return { ok: true, text: "finished" };
      return null;
    } },
    event: { listen: async (n, f) => { on[n] = f; return () => {}; } },
    window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) },
  };
  for (const n of names) {
    try { w.eval(fs.readFileSync(path.join(ui, n), "utf8")); } catch (e) {
      const base = n.replace(".js", "");
      if (["kit", "live", "boot"].includes(base) || only.includes(base)) ok(false, n + " loads: " + e.message);
    }
  }
  await wait(30);
  const $ = (s) => w.document.querySelector(s);
  return { w, $, NM: w.NM, calls, on, state, main: () => $("#main"), n: (cmd) => calls.filter((c) => c[0] === cmd).length };
}
const words = (el) => (el ? el.textContent.replace(/\s+/g, " ") : "");
const FAKE = /\b(undefined|NaN|null|Infinity|Invalid Date|Sample data)\b|\[object Object\]/;
function clean(x, el, name) {
  const bad = words(el).match(FAKE);
  ok(!bad, name + ": no broken or sample text" + (bad ? ", found: ..." + words(el).slice(Math.max(0, bad.index - 40), bad.index + 40) + "..." : ""));
  ok(!el.querySelector("img[onerror]") && !x.w.HACKED, name + ": hostile names are shown as text (use esc)");
  ok(!/this page could not be shown/i.test(words(el)), name + ": draws without an error" + (/could not be shown/.test(words(el)) ? ": " + words(el).slice(0, 160) : ""));
}
const act = (a, t) => `[data-act="${a}"][data-target="${t}"]`;

/* page: texts that must be there, texts of the design that must be gone, buttons */
const PAGES = {
  dashboard: { must: ["37", "11.5 GB", "47", "5.5 TB", "2.5 TB", "2.5 MB/s", "searxng", "Restart of searxng finished"], not: ["649", "my_share", "516", "Paperless"], css: [act("pool.scrub", "tank1"), act("container.restart", "searxng"), "svg"] },
  containers: { must: ["crawl4ai", "searxng", "immich-server", "420 MB", "unhealthy"], not: ["erpnext-backend", "paperless"], css: [act("container.start", "crawl4ai"), act("container.restart", "searxng"), act("container.stop", "searxng"), '[data-ui="detail"][data-arg="searxng"]'], none: [act("container.stop", "crawl4ai")] },
  storage: { must: ["tank1", "5.5 TB", "2.5 TB", "sda", "sdb", "nvme0n1", "TESTDISK 4000", "passed", "standby", "failed", "38", "tank1/photos", "14"], not: ["279 GB", "my_share"], css: [act("pool.scrub", "tank1"), act("dataset.snapshot", "tank1/photos")] },
  updates: { must: ["Jellyfin", "1.4.7", "Vaultwarden"], not: ["paperless"], css: ["[data-needs-agent]"] },
  log: { must: ["Doctor checks passed", "Restart of searxng finished"], not: ["Recall by meaning", "Jellyfin library scan"], css: [] },
  cleanup: { must: ["Images", "Build Cache", "8.8 GB", "5.7 GB", "old_volume_7", "leftover-app"], not: [], css: ["[data-needs-agent]"] },
  issues: { must: ["Crawl4ai has stopped", "Exit code 1, for 25 min", "sudo docker logs --tail 60 crawl4ai"], not: [], css: [act("container.start", "crawl4ai"), act("log.tail", "crawl4ai")] },
  network: { must: ["2.5 MB/s", "512 KB/s"], not: [], css: ["svg"] },
  jobs: { must: ["Doctor check", "Nightly copy", "tank1/photos", "All containers running"], not: [], css: [act("job.run", "3")], none: [act("job.run", "12")] },
  laptop: { must: ["Claude desktop app", "Not running", "Share drive", "Reachable"], not: [], css: [] },
  settings: { must: [], not: [], css: ["#sAgent", "#sPoll", "#sNotif", "#sAfter", "#sRepeat", "#sSum", "#sTray", '#sKey[type="password"]', '[data-ui="saveSettings"]'] },
};

async function page(name) {
  const p = PAGES[name];
  for (const [label, view] of [["live", up()], ["server down", down()], ["some parts missing", half()]]) {
    const x = await open(view, [name]);
    ok(!!x.NM.pages[name], name + ": is registered with NM.page");
    x.NM.show(name); await wait(40);
    const el = x.main(), t = words(el);
    clean(x, el, name + " (" + label + ")");
    if (label !== "live") continue;
    const values = t + " " + [...el.querySelectorAll("input")].map((i) => i.value).join(" ");
    p.must.forEach((s) => ok(values.includes(s), `${name}: shows "${s}"`));
    p.not.forEach((s) => ok(!t.toLowerCase().includes(s.toLowerCase()), `${name}: design sample "${s}" is gone`));
    p.css.forEach((s) => ok(!!el.querySelector(s), `${name}: has ${s}`));
    (p.none || []).forEach((s) => ok(!el.querySelector(s), `${name}: has no ${s}`));
  }
  if (name === "settings") {
    const x = await open(up(), [name]);
    x.NM.show(name);
    const s = (id, v) => { const e = x.$(id); if (e) e.value = v; };
    s("#sPoll", "5"); s("#sKey", "secret-test-code");
    const b = x.$('[data-ui="saveSettings"]'); if (b) b.click();
    await wait(40);
    const c = x.calls.find((q) => q[0] === "save_prefs" && "pollMinutes" in q[1].prefs);
    ok(c && c[1].prefs.pollMinutes === 5, "settings: Save sends pollMinutes as the number 5");
    ok(x.calls.some((q) => q[0] === "set_agent_key" && q[1].key === "secret-test-code"), "settings: the access code goes to NM.setKey only");
    ok(!c || !JSON.stringify(c[1]).includes("secret-test-code"), "settings: the access code is not in the saved settings");
    ok(!x.w.document.body.innerHTML.includes("secret-test-code"), "settings: the access code is not shown on the page");
  }
}
async function shell() {
  const x = await open(up(), ["shell"]);
  ok(typeof x.NM.shell === "function", "shell: NM.shell exists");
  const t = words(x.$("#side")) + " " + words(x.$("#head"));
  ["Dashboard", "Issues", "Storage", "Containers", "Network", "Jobs", "Clean up", "Updates", "Laptop", "Log", "Settings", "192.168.1.10", "Connected", "nas-under-test", "1 d 2 h"].forEach((s) => ok(t.includes(s), `shell: shows "${s}"`));
  ["dashboard", "issues", "storage", "containers", "network", "jobs", "cleanup", "updates", "laptop", "log", "settings"].forEach((k) => ok(!!x.$(`#side [data-page="${k}"]`), `shell: menu item data-page="${k}"`));
  const b = x.$('#side [data-page="jobs"]'); if (b) b.click();
  ok(x.NM.current === "jobs" && !!x.$('#side .nav.on[data-page="jobs"]'), "shell: a click opens the page and marks it with class on");
  clean(x, x.$("#side"), "shell menu"); clean(x, x.$("#head"), "shell header");
  const y = await open(down(), ["shell"]);
  ok(!words(y.$("#side")).includes("Connected"), "shell: does not say Connected when the server is down");
  clean(y, y.$("#head"), "shell header (server down)");
}
async function drawer() {
  const x = await open(up(), ["drawer"]);
  ok(typeof x.NM.ui.detail === "function", "drawer: NM.ui.detail exists");
  if (!x.NM.ui.detail) return;
  x.NM.ui.detail("searxng"); await wait(700);
  const l = x.$("#layer"), t = words(l);
  ["searxng", "repo/searxng:1.2", "8088", "healthy", "line one"].forEach((s) => ok(t.includes(s), `drawer: shows "${s}"`));
  ok(!!l.querySelector(act("container.restart", "searxng")) && !!l.querySelector('[data-ui="close"]'), "drawer: has Restart and Close");
  ok(!t.includes("erpnext"), "drawer: design sample is gone");
  clean(x, l, "drawer");
  const c = l.querySelector('[data-ui="close"]'); if (c) c.click();
  ok(l.innerHTML === "", "drawer: Close empties the layer");
  x.NM.ui.detail("crawl4ai"); await wait(40);
  ok(!!l.querySelector(act("container.start", "crawl4ai")) && !l.querySelector(act("container.stop", "crawl4ai")), "drawer: a stopped container has Start and no Stop");
  clean(x, l, "drawer (stopped)");
  x.NM.ui.detail("no-such-name"); await wait(20);
  clean(x, l, "drawer (unknown name)");
}
async function core() {
  const x = await open(up(), []);
  ok(x.NM.connected() && x.NM.data().system.hostname === "nas-under-test", "core: reads the view at start");
  ok(x.NM.live().cpu === 37 && x.NM.history().length === 60, "core: live and history");
  x.NM.page("probe", () => '<button id="a" data-act="container.restart" data-target="searxng" data-label="Restart">R</button><button id="b" data-act="container.start" data-target="crawl4ai">S</button><button id="c" data-act="container.wipe" data-target="x">W</button><input id="i">' + (x.NM.read("apps").loading ? "reading" : "ready"));
  x.NM.show("probe");
  ok(words(x.main()).includes("reading"), "core: read says loading first");
  await wait(30);
  ok(words(x.main()).includes("ready") && x.n("read_view") === 1, "core: read answers once and redraws");
  x.$("#a").click(); await wait();
  ok(x.n("action") === 0, "core: first click on Restart does nothing on the server");
  x.$("#a").click(); await wait();
  ok(x.n("action") === 1, "core: second click runs it");
  x.$("#b").click(); await wait();
  ok(x.n("action") === 2, "core: Start needs one click");
  x.$("#c").click(); x.$("#c").click(); await wait();
  ok(x.n("action") === 2, "core: an unknown action is refused");
  x.on.live({ payload: { live: Object.assign({}, live, { cpu: 91 }) } });
  ok(x.NM.live().cpu === 91, "core: the live event replaces the reading");
  x.$("#i").focus(); x.$("#i").value = "typing"; x.NM.draw();
  ok(x.$("#i").value === "typing", "core: a redraw keeps the field being typed in");
  x.NM.page("broken", () => { throw new Error("boom"); }); x.NM.show("broken");
  ok(/could not be shown: boom/.test(words(x.main())), "core: a broken page shows an error, not a blank window");
  x.state.fail = "refresh"; await x.NM.refresh();
  ok(words(x.$("#errLine")).includes("test failure") && !x.$("#errLine").hidden, "core: a failed read is shown");
  x.NM.toast(EVIL, EVIL);
  ok(!x.$("#toasts img"), "core: messages are escaped");
}
(async () => {
  const want = process.argv[2] || "";
  const all = Object.assign({ core, shell, drawer }, Object.fromEntries(Object.keys(PAGES).map((k) => [k, () => page(k)])));
  let run = [want];
  if (want === "done") {
    const md = fs.readFileSync(path.join(root, "PROGRESS.md"), "utf8");
    run = ["core"].concat([...md.matchAll(/^- \[x\] \d+ (\w+)/gm)].map((m) => m[1]).filter((k) => all[k] && k !== "core"));
  }
  if (!run.every((k) => all[k])) { console.log("Use one of: done, " + Object.keys(all).join(", ")); process.exit(2); }
  for (const k of run) { try { await all[k](); } catch (e) { ok(false, k + ": the test stopped: " + e.stack.split("\n").slice(0, 3).join(" ")); } }
  console.log(`RESULT ${pass} OK, ${fail} FAIL`);
  process.exit(fail ? 1 : 0);
})();
