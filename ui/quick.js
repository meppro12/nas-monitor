"use strict";
/* NAS Monitor 4.3: the quick view beside the clock and the small window, one design for both. How the window goes to the tray and comes back. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, fmtRate, ico, bt, ib, spark } = NM.kit;
const T = window.__TAURI__ || {}, root = document.documentElement, $ = (id) => document.getElementById(id), ease = "cubic-bezier(.2,.8,.2,1)";
const on = () => NM.motionOn && NM.motionOn();
let label = "";
try { label = T.window && T.window.getCurrentWindow ? T.window.getCurrentWindow().label || "" : ""; } catch (e) { /* a test page has no window */ }
NM.isPanel = label === "panel";
if (NM.isPanel) { root.toggleAttribute("data-mini", true); root.toggleAttribute("data-panel", true); NM.current = "panel"; }

/* ---------- to the tray and back ---------- */
let going = false;
NM.leave = async (cmd) => {
    if (going) return;
    going = true;
    const b = document.body;
    if (NM.hidePeek) NM.hidePeek();
    /* it shrinks towards the clock, so the eye knows where it went */
    const a = on() ? b.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(18px) scale(.985)" }], { duration: 130, easing: "ease-in", fill: "forwards" }) : null;
    try { if (a) await a.finished; await NM.call(cmd); } catch (e) { NM.error(String((e && e.message) || e)); }
    if (a) a.cancel();
    going = false;
};
const arrive = () => { if (on()) document.body.animate([{ opacity: 0, transform: "translateY(14px)" }, { opacity: 1, transform: "none" }], { duration: 170, easing: ease }); };
NM.autostart = false;
const auto = async (v) => { try { NM.autostart = !!(await NM.call("autostart", { on: v == null ? null : v })); return true; } catch (e) { return false; } };
NM.setAutostart = async (v) => { if (v !== NM.autostart && !(await auto(v))) NM.toast("Start with Windows not changed", "Windows refused it"); };
NM.ui.openMain = (page) => { if (NM.isPanel) { NM.call("open_main", { page: page || NM.prefs.ui && NM.prefs.ui.lastPage || "dashboard" }).catch(() => {}); } else NM.ui.big(page); };

/* ---------- the page ---------- */
const clock = (ms) => new Date(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
const line = (key, cls) => { const v = NM.history().map((r) => num(r[key])).filter((x) => x != null); return v.length < 2 ? "" : spark(v, 96, 22, cls); };
const tile = (name, value, pic) => `<div class="qt"><span class="lbl">${name}</span><b class="num">${value}</b><div class="qs">${pic}</div></div>`;
const meter = (p, warn) => `<span class="meter ${warn ? "warn" : ""}"><b style="width:${Math.max(0, Math.min(100, num(p) || 0))}%"></b></span>`;
const pc = (v) => (num(v) == null ? "not known" : Math.round(num(v)) + '<span class="unit">%</span>');
const problem = (i) => {
    const a = list(i.actions).find((x) => x.action !== "log.tail"), f = NM.followOf(i);
    return `<div class="qi" data-issue="${esc(i.id)}"><button type="button" class="qi1" data-ui="openMain" data-arg="issues"><i class="dotc" style="background:var(--${i.level === "fail" ? "fail" : "warn"})"></i><span><b>${esc(i.title)}</b><small>${esc(NM.causeOf(i))}</small></span></button>${f || `<div class="hact">${a ? bt(/restart/.test(a.action) ? "restart" : "play", a.label, "pri", { act: a.action, target: a.target, label: a.label }) : ""}${bt("jobs", "Later", "", { ui: "later", arg: i.id })}${bt("x", "Ignore", "", { ui: "ignore", arg: i.id })}</div>`}</div>`;
};
function quick() {
    const v = NM.view || {}, up = NM.connected(), s = NM.state(), l = NM.live(), m = l.mem || {}, net = l.net || {}, d = NM.data(), open = NM.openIssues().sort((a, b) => (a.level === "fail" ? 0 : 1) - (b.level === "fail" ? 0 : 1));
    const boxes = list(d.containers), run = boxes.filter((c) => c.state === "running").length, pool = list((d.storage || {}).pools).find((p) => !/^boot/.test(p.name)), paused = num(v.paused) || 0;
    const sub = !v.agent ? "Reading the server" : up ? `${boxes.length ? run + " containers run" : ""}${v.at ? ", read at " + clock(v.at) : ""}` : "Away from home without the VPN, or the server is off";
    const head = `<div class="qh">${NM.logo(v.agent ? s : "off", 42)}<div><b>${v.agent ? NM.WORDS[s] : "One moment"}</b><span class="lbl">${sub}</span></div>${NM.isPanel ? ib("ext", "Open the window", "", { ui: "openMain" }) : ""}</div>`;
    const grid = up ? `<div class="qg">${tile("Processor", pc(l.cpu), line("cpu", "info"))}${tile("Memory", num(m.used) == null ? "not known" : fmtBytes(m.used), meter(num(m.total) ? 100 * m.used / m.total : 0, num(m.total) && m.used / m.total > .9))}${tile("Heat", num(l.temp) == null ? "not known" : Math.round(l.temp) + '<span class="unit">C</span>', line("temp", "ok"))}${pool ? tile("Pool " + esc(pool.name), pc(pool.cap), meter(pool.cap, num(pool.cap) >= 85)) : ""}${tile("Download", fmtRate(net.rx), line("rx", "info"))}${l.gpu ? tile("Graphics", pc(l.gpu.util), line("gpu", "d3")) : tile("Upload", fmtRate(net.tx), line("tx", "d3"))}</div>` : "";
    const most = NM.isPanel ? 3 : 1, work = NM.workTag();
    const body = !up ? (v.agent ? `<div class="qn"><p class="lbl">${esc((v.agent && v.agent.error) || "")}</p>${bt("restart", "Try again", "pri", { ui: "refresh" })}</div>` : "") : open.length ? `<div class="qp">${open.slice(0, most).map(problem).join("")}${open.length > most ? `<button type="button" class="qm" data-ui="openMain" data-arg="issues">and ${open.length - most} more</button>` : ""}</div>` : `<div class="qn fine2">${ico("check")}<span>Nothing needs you</span></div>`;
    const dj = NM.doctorJob();
    const foot = `<div class="qf">${NM.isPanel ? "" : bt("grid", "Full window", "pri", { ui: "big" })}${up && dj ? bt("doctor", "Run Doctor", "", { act: "job.run", target: dj, label: "Doctor" }) : ""}<span class="sp"></span>${paused ? bt("bell", "Paused until " + clock(paused), "", { ui: "pause", arg: 0 }) : ib("pause", "Pause notices for 1 hour", "", { ui: "pause", arg: 60 })}${NM.isPanel ? ib("set", "Settings", "", { ui: "openMain", arg: "settings" }) : ""}</div>`;
    return `<div class="quick">${head}${work ? `<div>${work}</div>` : ""}${grid}${body}${foot}</div>`;
}
NM.pages.mini = quick;
NM.pages.panel = quick;

/* ---------- the panel: as high as what it shows, still while it is closed ---------- */
let open = !NM.isPanel, tall = 0;
const fit = () => {
    const q = document.querySelector("#main .quick");
    if (!q) return;
    const h = Math.ceil(q.getBoundingClientRect().height + 2 * 16 * (Number(getComputedStyle(root).getPropertyValue("--z")) || 1) + 2);
    if (Math.abs(h - tall) > 1) { tall = h; NM.call("panel_fit", { height: h }).catch(() => {}); }
};
if (NM.isPanel) {
    const draw = NM.draw;
    let first = true;
    NM.draw = () => { if (!open && !first) return; if (NM.view) first = false; NM.current = "panel"; draw(); fit(); };
    NM.show = () => {};
    document.addEventListener("keydown", (e) => {
        if ((e.ctrlKey || e.metaKey) && /^[kb]$/i.test(e.key)) { e.stopImmediatePropagation(); e.preventDefault(); }
        if (e.key === "Escape" && !$("peek")) NM.call("panel_hide").catch(() => {});
    }, true);
}
if (T.event && T.event.listen) {
    T.event.listen("prefs", async () => { try { NM.prefs = (await NM.call("load_prefs")) || NM.prefs; } catch (e) { return; } await auto(); NM.draw(); });
    if (NM.isPanel) T.event.listen("panel", (e) => { open = !!e.payload; if (open) { NM.draw(); arrive(); } else if (NM.hidePeek) NM.hidePeek(); });
    else {
        T.event.listen("shown", arrive);
        T.event.listen("goto", (e) => { const p = String(e.payload); NM.ui.close(); if (!NM.pages[p]) return; if (NM.isSmall()) NM.ui.big(p); else NM.show(p); });
    }
}
auto().then(() => { if (NM.current === "settings") NM.draw(); });
})();
