"use strict";
/* First start, own names, laptop checks, update folder, settings file. node tests/own_test.js */
const fs = require("fs"), path = require("path");
const src = fs.readFileSync(path.join(__dirname, "pages_test.js"), "utf8").split("/* page: texts that must be there")[0];
const H = new Function("require", "__dirname", "console", src + "\n;return { open, up, PREFS, words, wait };")(require, __dirname, { log() {} });
let pass = 0, fail = 0;
const ok = (c, t) => { if (c) { pass++; console.log("  OK " + t); } else { fail++; console.log("  FAIL " + t); } };
const start = async (more) => { Object.keys(H.PREFS).forEach((k) => { if (["names", "laptopChecks", "updateFolder", "quietChecks"].includes(k)) delete H.PREFS[k]; }); Object.assign(H.PREFS, { agent: "http://192.168.1.10:30580", ui: { lastPage: "dashboard" } }, more); return H.open(H.up(), []); };
const set = (x, id, v) => { x.w.document.getElementById(id).value = v; };
const saved = (x) => x.calls.filter((c) => c[0] === "save_prefs").map((c) => c[1].prefs);
(async () => {
  let x = await start({ agent: "" });
  for (const p of ["dashboard", "storage", "log"]) { x.NM.show(p); await H.wait(); ok(/Welcome to NAS Monitor/.test(H.words(x.main())), p + ": welcome without a server address"); }
  x.NM.show("settings"); await H.wait(); ok(!/Welcome/.test(H.words(x.main())), "settings can be opened without an address");
  ok(/No server yet/.test(H.words(x.$("#side"))), "the menu says that there is no server yet");
  x.NM.show("dashboard"); await H.wait(); await x.NM.ui.connect(); ok(!saved(x).some((p) => "agent" in p), "nothing is saved without address and code");
  set(x, "wAgent", "http://10.0.0.5:30580/"); set(x, "wKey", "test-code"); await x.NM.ui.connect(); await H.wait(40);
  ok(saved(x).some((p) => p.agent === "http://10.0.0.5:30580"), "connect saves the address"); ok(x.calls.some((c) => c[0] === "set_agent_key" && c[1].key === "test-code"), "connect stores the code"); ok(!JSON.stringify(saved(x)).includes("test-code"), "the code is not in the settings");
  x = await start({ names: { searxng: "My search | Private | bolt", immich: "Photos of us" } }); x.NM.show("containers"); await H.wait();
  const t = H.words(x.main()); ok(t.includes("My search"), "an own name is shown"); ok(t.includes("Photos of us"), "an own name holds for every part of an app");
  ok(x.w.NM_NAMES.known("grafana").title === "Grafana" && x.w.NM_NAMES.known("immichx").title !== "Photos of us", "other names stay");
  ok(!x.w.document.querySelector("#main img[onerror]"), "hostile names are text"); x = await start({ names: { searxng: '<img src=x onerror="window.HACKED=1">' } }); x.NM.show("containers"); await H.wait(); x.NM.show("settings"); await H.wait(); ok(!x.w.document.querySelector("img[onerror]") && !x.w.HACKED, "a hostile own name is text");
  x = await start({ laptopChecks: [{ kind: "folder", value: "\\\\nas\\media", title: "Media" }] }); x.NM.show("laptop"); await H.wait(); ok(H.words(x.main()).includes("Media") && H.words(x.main()).includes("\\\\nas\\media"), "a laptop check is listed");
  set(x, "cKind", "program"); set(x, "cValue", "onedrive"); await x.NM.ui.checkAdd(); ok(saved(x).pop().laptopChecks.length === 2, "a check can be added"); await x.NM.ui.checkDrop("0"); ok(saved(x).pop().laptopChecks.every((c) => c.title !== "Media"), "a check can be removed");
  x.NM.show("settings"); await H.wait(); const s = H.words(x.main()); ["Your own names", "Updates of this app", "Settings file"].forEach((k) => ok(s.includes(k), "settings has the card " + k));
  ok((await x.NM.useFile("{}")) === false && (await x.NM.useFile("no json")) === false, "a wrong file is refused");
  ok(await x.NM.useFile(JSON.stringify({ nasMonitorSettings: 1, names: { a: "B" }, key: "x", closeToTray: false })), "a settings file is taken over"); const l = saved(x).pop(); ok(l.names.a === "B" && !("key" in l) && !("closeToTray" in l), "only the personal parts are read from it");
  const v = H.up(), d = v.agent.data; d.storage.pools = [{ name: "/srv", size: 1e12, alloc: 4e11, free: 6e11, cap: 40, health: "ONLINE", plain: true }]; d.storage.datasets = []; d.doctor = null; d.system.plain = true;
  x = await H.open(v, []); x.NM.show("storage"); await H.wait(); ok(H.words(x.main()).includes("/srv") && !/Scrub/.test(H.words(x.main())), "a server without ZFS shows its disks and no scrub");
  x.NM.show("dashboard"); await H.wait(); ok(!x.$('[data-act="pool.scrub"]') && !/undefined|NaN/.test(H.words(x.main())), "the dashboard of a server without ZFS is whole");
  const all = fs.readdirSync(path.join(__dirname, "../ui")).filter((f) => /\.(js|css|html)$/.test(f)).map((f) => fs.readFileSync(path.join(__dirname, "../ui", f), "utf8")).join("\n");
  ok(!/\/mnt\/data\/|\/home\//i.test(all), "nothing personal is left in the window files");
  console.log(`RESULT ${pass} OK, ${fail} FAIL`); process.exit(fail ? 1 : 0);
})().catch((e) => { console.log("  FAIL test stopped: " + e.stack.slice(0, 500)); process.exit(1); });
