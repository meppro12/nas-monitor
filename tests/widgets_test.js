"use strict";
/* Acceptance test of the dashboard widgets. */
const fs = require("fs"), path = require("path");
const src = fs.readFileSync(path.join(__dirname, "pages_test.js"), "utf8").split("/* page: texts that must be there")[0].replace(/^#!.*/, "");
const H = new Function("require", "__dirname", "console", src + "\n;return { open, up, PREFS, words, wait };")(require, __dirname, { log() {} });
let pass = 0, fail = 0;
const ok = (c, t) => { if (c) { pass++; console.log("  OK " + t); } else { fail++; console.log("  FAIL " + t); } };
const NEW = ["gpu", "cpu", "memory", "temperature", "apps", "containers", "jobs"];
const step = process.argv[2] || "all", run = (s) => step === "all" || step === s;
const FAKE = /\b(undefined|NaN|null|Infinity)\b|\[object Object\]/;
async function start(ui, view) { H.PREFS.ui = Object.assign({ lastPage: "dashboard" }, ui); const x = await H.open(view || H.up(), ["dashboard", "editmode", "widgets", "gallery", "motion"]); x.NM.show("dashboard"); await H.wait(30); return x; }
const card = (x, id) => x.w.document.querySelector(`.board>[data-card="${id}"]`);
(async () => {
  if (run("layout")) {
    let x = await start({}), L = x.NM.layout();
    ok(L.w("system") === 2 && L.h("system") === 3, "system is 2 wide and 3 high by default");
    ok(L.w("services") === 4 && L.h("services") === 6, "services is 4 wide and 6 high by default");
    ok(L.h("activity") === 6, "activity is 6 high by default");
    ok(Math.abs(L.px("system") - (82 * 3 + 12 * 2 - 26)) < 1, "row height of the script matches the style file");
    const s = card(x, "services");
    ok(s && ["c4", "r6", "w2", "h2"].every((c) => s.classList.contains(c)), "a card has the classes c4 r6 w2 h2");
    x = await start({ grid: 6, spans: { system: 6, network: 1, disks: 7 }, rows: { system: 9, network: 2 }, added: ["disks"], cards: ["system"] }); L = x.NM.layout();
    ok(L.w("system") === 6 && L.h("system") === 9 && L.w("network") === 1 && L.h("network") === 2, "sizes from 1 to 6 wide and 2 to 9 high are kept");
    ok(L.w("disks") === 2, "a size out of range falls back to the default");
    x.NM.ui.editLayout(); await H.wait();
    const rz = x.w.document.querySelector('[data-size="network"]');
    rz.dispatchEvent(new x.w.KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true })); await H.wait();
    ok(x.NM.layout().w("network") === 2, "the arrow keys resize a card");
    await x.NM.ui.layoutSave(); await H.wait();
    const p = x.calls.filter((c) => c[0] === "save_prefs").pop();
    ok(p && JSON.stringify(p[1]).includes('"grid":6'), "saving a layout writes grid 6");
    const v = H.up(); v.agent.data.containers = Array.from({ length: 40 }, (_, i) => Object.assign({}, v.agent.data.containers[1], { name: "box-" + i }));
    x = await start({}, v); const c = card(x, "services"), n = c.querySelectorAll(".svc").length, m = c.querySelector(".more");
    ok(n > 0 && n < 40 && m && m.textContent.includes("Show " + (40 - n) + " more"), "a long list says how many more there are");
    ok(m && m.dataset.page === "containers", "Show more opens the containers page");
    ok(!card(await start({}), "services").querySelector(".more"), "a short list has no Show more");
  }
  if (run("small")) {
    const x = await start({ grid: 6, added: ["gpu", "cpu", "memory", "temperature"], cards: ["gpu", "cpu", "memory", "temperature"] }), t = (id) => H.words(card(x, id));
    ["gpu", "cpu", "memory", "temperature"].forEach((id) => { ok(card(x, id), id + " is on the dashboard"); ok(!FAKE.test(t(id)), id + " has no broken text"); ok(card(x, id) && card(x, id).querySelector(".spark svg"), id + " has a graph"); });
    ok(/37\s*%/.test(t("cpu")) && t("cpu").includes("load 1.25"), "cpu shows value and load");
    ok(t("memory").includes("11.5 GB") && t("memory").includes("of 32"), "memory shows used and total");
    ok(/47/.test(t("temperature")) && t("temperature").includes("Normal"), "temperature shows value and Normal");
    ok(/12\s*%/.test(t("gpu")) && /2(\.0)? GB/.test(t("gpu")) && /8(\.0)? GB/.test(t("gpu")), "gpu shows load and memory");
    const v = H.up(); v.agent.data.resources.live.gpu = null; const y = await start({ grid: 6, added: ["gpu"], cards: ["gpu"] }, v);
    ok(/no data/i.test(H.words(card(y, "gpu"))) && !/0\s*%/.test(H.words(card(y, "gpu"))), "gpu without a reading says no data, never 0");
  }
  if (run("lists")) {
    const x = await start({ grid: 6, added: ["apps", "containers", "jobs"], cards: ["apps", "containers", "jobs"] }), t = (id) => H.words(card(x, id));
    ["apps", "containers", "jobs"].forEach((id) => { ok(card(x, id), id + " is on the dashboard"); ok(!FAKE.test(t(id)), id + " has no broken text"); });
    const a = card(x, "apps");
    ok(a && a.querySelectorAll('.apx[data-ui="detail"]').length === 4, "apps shows one tile per container");
    ok(a && a.querySelector(".apx.bad"), "a stopped or unhealthy app is marked");
    ok(a && !a.querySelector("img[onerror]") && !x.w.HACKED, "hostile names are shown as text");
    ok(/3\s*running/.test(t("containers")), "containers counts the running ones");
    ok(/Stopped\s*1/.test(t("containers")) && /Unhealthy\s*1/.test(t("containers")), "containers counts stopped and unhealthy");
    ok(t("jobs").includes("Doctor check") && t("jobs").includes("Nightly copy"), "jobs lists the jobs");
  }
  if (run("gallery")) {
    const x = await start({ grid: 6 }); x.NM.ui.editLayout(); await H.wait();
    const g = [...x.w.document.querySelectorAll(".gal .gi")].map((e) => e.dataset.arg);
    ok(NEW.every((id) => g.includes(id)), "the gallery offers every new widget");
    ok(!g.includes("system"), "the gallery leaves out what is on the dashboard");
    ok([...x.w.document.querySelectorAll(".gal .gi")].every((e) => e.querySelector("svg") && e.querySelector("b") && e.querySelector("small")), "every entry has an icon, a name and a description");
    x.NM.ui.cardAdd("gpu"); await H.wait();
    ok(card(x, "gpu"), "a widget can be added");
    const b = [...card(x, "gpu").querySelectorAll(".szs button")];
    ok(b.map((e) => e.textContent).join(" ") === "S M L XL", "a widget has the sizes S M L XL");
    x.NM.ui.cardSize("gpu:L"); await H.wait();
    ok(x.NM.layout().w("gpu") === 2 && x.NM.layout().h("gpu") === 4, "size L is 2 wide and 4 high");
    ok(card(x, "gpu").querySelector('.szs button.on').textContent === "L", "the size in use is marked");
  }
  if (run("motion")) {
    const x = await start({ grid: 6 });
    ok(!x.w.document.querySelector(".view.enter"), "no entrance when Windows asks for less motion");
    x.NM.draw(); await H.wait(700); x.NM.draw(); await H.wait();
    ok(!x.w.document.querySelector(".view.enter"), "a normal refresh does not start the entrance again");
    const css = fs.readFileSync(path.join(__dirname, "../ui/design.css"), "utf8"), cu = fs.readFileSync(path.join(__dirname, "../ui/customize.js"), "utf8");
    ["ocean", "forest", "sand"].forEach((n) => { ok(css.includes(`data-look=${n}]`), n + " has its colours"); ok(cu.includes(`"${n}"`), n + " can be chosen"); });
    ok(fs.readFileSync(path.join(__dirname, "../ui/motion.js"), "utf8").includes("prefers-reduced-motion"), "Windows reduced motion is respected");
  }
  console.log(`RESULT ${pass} OK, ${fail} FAIL`); process.exit(fail ? 1 : 0);
})().catch((e) => { console.log("  FAIL test stopped: " + e.stack.slice(0, 600)); console.log(`RESULT ${pass} OK, ${fail + 1} FAIL`); process.exit(1); });
