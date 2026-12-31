"use strict";
/* NAS Monitor 4: the logo, Performance, internet watch, who is connected, notices, small window, reports, web pages of containers, snapshot lists. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, fmtRate, ico, bt, ib, chart, sic, loading, empty, failed, known } = NM.kit;
const T = window.__TAURI__ || {}, root = document.documentElement, layer = () => document.getElementById("layer");
const text = (e) => String((e && e.message) || e || "No answer");
const pc = (v) => (num(v) == null ? "not known" : Math.round(num(v)) + " %");
const at = (ms) => new Date(ms), clock = (ms) => at(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }), day = (ms) => at(ms).toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });

/* ---------- the logo: an N of two drives and a link, its light shows the state ---------- */
NM.logo = (state, size) => `<span class="lg4 ${state}" style="--s:${size}px" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M6.75 17.4V6.6L17.25 17.4V12.2"/><circle cx="17.25" cy="6.7" r="2.35"/></svg></span>`;
/* an alert the person has dealt with: it stays in the list, but the state, the logo and the counters are fine again */
NM.handled = (i) => {
    const m = list((NM.prefs || {}).muted).find((x) => x.id === i.id), s = num(i.snoozed_until);
    if (m && !num(m.until)) return "Ignored";
    if (m && m.until > Date.now()) { const d = new Date(m.until); return "Quiet until " + (m.until - Date.now() > 864e5 ? d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }) + " " : "") + clock(m.until); }
    return i.ack ? "Acknowledged" : s ? "Quiet until " + clock(s * 1000) : "";
};
NM.openIssues = () => list(NM.view && NM.view.issues).filter((i) => !NM.handled(i));
NM.issueOf = (name) => list(NM.view && NM.view.issues).find((i) => String(i.id || "").split(":").slice(1).join(":") === name || list(i.actions).some((a) => a.target === name));
/* stopped, and the person said that is fine */
NM.restful = (c) => { if (c.state === "running") return false; const i = NM.issueOf(c.name); return !!i && !!NM.handled(i); };
NM.state = () => {
    if (NM.view && !NM.connected()) return "off";
    const i = NM.openIssues();
    return i.some((x) => x.level === "fail") ? "fail" : i.length ? "warn" : "ok";
};
const WORDS = NM.WORDS = { ok: "Everything runs", warn: "All running, something to check", fail: "There is a problem", off: "No answer from the server" };
const upd = { state: "new", current: "", newer: "", text: "" };

/* the agent on the server must be new enough; said plainly, never a made up value */
NM.v31 = () => { const v = String(NM.data().agent || "0").split(".").map(Number); return v[0] > 3 || (v[0] === 3 && (v[1] || 0) >= 1); };
const old = (what) => `<div class="card"><div class="ch"><h2>${what}</h2></div>${empty("Needs NAS Agent 3.1 on the server. The one there now is " + (NM.data().agent || "not known") + ".")}</div>`;
const down = () => `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;
const bar = (v, max, cls) => `<span class="meter ${cls || ""}"><b style="width:${Math.max(0, Math.min(100, max ? 100 * v / max : 0)).toFixed(1)}%"></b></span>`;

/* ---------- performance ---------- */
const CHIP = { coretemp: "Processor", k10temp: "Processor", zenpower: "Processor", nvme: "NVMe disk", drivetemp: "Disk", acpitz: "Mainboard", iwlwifi_1: "Wi-Fi", pch_cannonlake: "Chipset" };
function hottest(rows) {
    const by = {};
    rows.forEach((t) => { const k = CHIP[t.chip] || (/^pch/.test(t.chip) ? "Chipset" : t.chip); if (!by[k] || by[k].c < t.c) by[k] = Object.assign({}, t, { n: k }); });
    return Object.values(by).sort((a, b) => b.c - a.c);
}
const who = (r) => (r.container ? `${sic(r.container)}<span class="ml"><b>${esc(known(r.container).title)}</b><small>${esc(r.name)}${r.count > 1 ? ", " + r.count + " processes" : ""}</small></span>` : `<span class="sic gly">${ico("set")}</span><span class="ml"><b>${esc(r.name)}</b><small>The system itself${r.count > 1 ? ", " + r.count + " processes" : ""}</small></span>`);
NM.page("performance", function () {
    const top = `<div class="toolbar"><h1>Performance</h1><span class="sp"></span>${NM.rangeSeg()}</div>`;
    if (!NM.connected()) return top + down();
    const l = NM.live(), m = l.mem || {}, g = l.gpu, cores = Array.isArray(l.cores) ? l.cores : [], load = Array.isArray(l.load) ? l.load : [], h = list(NM.points());
    const r = NM.v31() ? NM.readEvery("performance", null, 5) : null, pw = (r && r.gpu_power) || {};
    const total = num(m.total) || 0, part = (v, c, n) => ({ v: num(v) || 0, c, n }), mem = [part(m.used, "--d1", "Programs"), part(m.arc, "--d2", "ZFS cache"), part(m.free, "--border-strong", "Free")];
    const cpu = `<div class="card"><div class="ch"><h2>Processor</h2><span class="sub num">${cores.length ? cores.length + " threads" : ""}</span></div><div class="big num">${pc(l.cpu)}</div><div class="cores">${cores.map((c, i) => `<i data-peek="core:${i}"><b style="height:${Math.max(3, Math.min(100, c))}%" class="${c > 90 ? "hot" : ""}"></b></i>`).join("")}</div><div class="kv"><span>Load, 1, 5 and 15 min</span><span class="num">${load.length ? load.map((x) => Number(x).toFixed(2)).join(", ") : "not known"}</span><span>Temperature</span><span class="num">${num(l.temp) == null ? "not known" : Math.round(l.temp) + " C"}</span></div></div>`;
    const ram = `<div class="card"><div class="ch"><h2>Memory</h2><span class="sub num">${total ? fmtBytes(total) : ""}</span></div><div class="big num">${fmtBytes(m.used)}<span class="unit">used by programs</span></div><div class="stack" style="margin:14px 0 12px">${mem.map((x) => `<b style="flex-grow:${total ? (x.v / total).toFixed(4) : 0};background:var(${x.c})"></b>`).join("")}</div><div class="kv">${mem.map((x) => `<span><i class="dotc" style="background:var(${x.c})"></i>${x.n}</span><span class="num">${fmtBytes(x.v)}</span>`).join("")}<span>Swap in use</span><span class="num">${fmtBytes(m.swap_used)}</span></div></div>`;
    const gpu = `<div class="card"><div class="ch"><h2>Graphics card</h2><span class="sub">${g ? esc(g.name) : ""}</span></div>${g ? `<div class="big num">${pc(g.util)}</div>${`<div style="margin:14px 0 12px">${bar(num(g.mem_used) || 0, num(g.mem_total) || 0)}</div>`}<div class="kv"><span>Memory</span><span class="num">${fmtBytes(g.mem_used)} of ${fmtBytes(g.mem_total)}</span><span>Temperature</span><span class="num">${num(g.temp) == null ? "not known" : num(g.temp) + " C"}</span>${num(pw.watt) == null ? "" : `<span>Power</span><span class="num">${num(pw.watt).toFixed(0)} W${num(pw.limit) == null ? "" : " of " + num(pw.limit).toFixed(0) + " W"}</span>`}${r ? list(r.gpu_apps).map((a) => `<span>${esc(a.container ? known(a.container).title : a.name)}</span><span class="num">${fmtBytes(a.mem)}</span>`).join("") : ""}</div>` : empty("No graphics card found")}</div>`;
    const line = (key, title, unit, cls, max) => {
        if (h.length < 2) return empty("No history yet");
        const v = h.map((x) => num(x[key]) || 0), hi = max || Math.max(10, ...v) * 1.15;
        return chart({ w: 548, h: 180, L: 48, min: 0, max: hi, ticks: [0, hi / 2, hi], fmt: (x) => Math.round(x) + unit, tip: (x) => Math.round(num(x) * 10) / 10 + unit, t: h.map((x) => num(x.t)), xl: NM.axis(h, 5), series: [{ v, cls }] });
    };
    const charts = `<div class="cols2">${[["cpu", "Processor use", " %", "info", 100], ["mem", "Memory used by programs", " %", "acc", 100], ["temp", "Processor temperature", " C", "ok", 0], ["gpu", "Graphics card use", " %", "d3", 100]].map((c) => `<div class="card go" data-ui="metric" data-arg="${c[0]}" role="button" tabindex="0"><div class="ch"><h2>${c[1]}</h2><span class="sp"></span>${ico("chev")}</div>${line(...c)}</div>`).join("")}</div>`;
    if (!r) return `${top}<div class="cols3">${cpu}${ram}${gpu}</div>${charts}${old("Programs and sensors")}`;
    const cols = 'style="--c:28px minmax(0,1fr) 110px 76px"', bad = r.error ? `<div class="card">${failed(r.error, { reload: "performance" })}</div>` : "";
    const table = (title, rows, val, word) => { const max = Math.max(1, ...rows.map(val)); return `<div class="card fitg"><div class="ch"><h2>${title}</h2><span class="sub">Right now</span></div>${r.loading ? loading() : rows.map((x) => `<div class="gr${x.container ? " go" : ""}" ${cols}${x.container ? ` data-ui="detail" data-arg="${esc(x.container)}" data-peek="box:${esc(x.container)}" role="button" tabindex="0"` : ""}>${who(x)}${bar(val(x), max)}<span class="r num">${word(x)}</span></div>`).join("") || empty("Nothing to show")}</div>`; };
    const temps = hottest(list(r.temps)), fans = list(r.fans);
    const heat = `<div class="card fitg"><div class="ch"><h2>Temperatures</h2><span class="sub">Hottest sensor of each part</span></div>${r.loading ? loading() : temps.map((t) => { const lim = num(t.limit) || 100; return `<div class="gr" style="--c:minmax(0,1fr) 110px 120px"><span>${esc(t.n)}</span>${bar(t.c, lim, t.c > lim * .9 ? "warn" : "")}<span class="r num">${t.c} C${num(t.limit) ? `<span class="lbl"> of ${Math.round(lim)}</span>` : ""}</span></div>`; }).join("") || empty("No sensors reported")}${fans.map((f) => `<div class="gr" style="--c:minmax(0,1fr) 120px"><span>Fan ${esc(f.label)}</span><span class="r num">${num(f.rpm)} rpm</span></div>`).join("")}</div>`;
    return `${top}<div class="cols3">${cpu}${ram}${gpu}</div>${bad}<div class="cols2">${table("Uses most processor", list(r.by_cpu), (x) => num(x.cpu) || 0, (x) => num(x.cpu).toFixed(1) + " %")}${table("Uses most memory", list(r.by_mem), (x) => num(x.mem) || 0, (x) => fmtBytes(x.mem))}</div>${charts}${heat}<div class="lbl">100 % is one processor thread. Memory that programs share is counted for each of them.</div>`;
});

/* ---------- internet watch, on the Network page and as a card ---------- */
const KIND = { names: "Name lookup failed", internet: "No internet", router: "Router did not answer" };
const secs = (s) => (s < 3600 ? Math.max(1, Math.round(s / 60)) + " min" : span(s));
const strip = (h) => {
    /* 48 half hours; an empty one has no reading yet */
    const now = Date.now() / 1000, a = Array.from({ length: 48 }, () => null);
    h.forEach((x) => { const i = 47 - Math.floor((now - num(x.t)) / 1800); if (i >= 0 && i < 48) a[i] = (a[i] || 0) + (num(x.bad) || 0); });
    return `<span class="strip wide">${a.map((v) => `<i class="${v == null ? "n" : v > 5 ? "f" : v ? "w" : ""}"></i>`).join("")}</span>`;
};
const link = (label, now, d, key) => { const v = num((now || {})[key]), p = num((d || {})[key]); return `<div class="stat3"><span class="lbl">${label}</span><b class="num ${now && v == null ? "t-fail" : ""}">${!now ? "Reading" : v == null ? "No answer" : (v < 10 ? v.toFixed(1) : Math.round(v)) + " ms"}</b><span class="lbl num">${p == null ? "" : p + " % in 24 h"}</span></div>`; };
NM.internet = function () {
    if (!NM.v31()) return old("Internet");
    const r = NM.readEvery("internet", null, 30);
    if (r.loading) return `<div class="card"><div class="ch"><h2>Internet</h2></div>${loading()}</div>`;
    if (r.error) return `<div class="card"><div class="ch"><h2>Internet</h2></div>${failed(r.error, { reload: "internet" })}</div>`;
    const n = r.now, h = list(r.history), good = n && num(n.names) != null && num(n.internet) != null, o = list(r.outages), w = r.week || {};
    const since = num(r.since), lbl = since && Date.now() / 1000 - since < 6 * 86400 ? "since " + at(since * 1000).toLocaleDateString("en-GB") : "in 7 days";
    const rows = o.slice(0, 8).map((x) => `<div class="gr" style="--c:minmax(0,1fr) 150px 90px"><span>${KIND[x.kind] || "Fault"}${x.open ? ' <span class="tag fail">now</span>' : ""}</span><span class="num lbl">${at(x.from * 1000).toLocaleDateString("en-GB")} ${clock(x.from * 1000)}</span><span class="r num">${secs(num(x.seconds) || 0)}</span></div>`).join("");
    return `<div class="cols2"><div class="card"><div class="ch"><h2>Internet</h2><span class="tag ${good ? "ok" : n ? "fail" : "mute"}">${good ? "Works" : n ? "Fault" : "Reading"}</span><span class="sp"></span><span class="lbl">read every minute</span></div><div class="stats3">${link("Router", n, r.day, "router")}${link("Name lookup", n, r.day, "names")}${link("Internet", n, r.day, "internet")}</div>${strip(h)}<div class="lbl axis"><span>24 h ago</span><span>Now</span></div><div class="kv" style="margin-top:10px"><span>Router</span><span class="num">${esc(r.gateway || "not known")}</span><span>Name servers</span><span class="num">${esc((Array.isArray(r.name_servers) ? r.name_servers : []).join(", ") || "none")}</span></div>${Array.isArray(r.name_servers) && r.name_servers.length === 1 && num(w.names) < 99.5 ? '<div class="lbl" style="white-space:normal;margin-top:10px">Only one name server is set. A second one in TrueNAS, Network, Global Configuration, covers the moments when the first does not answer.</div>' : ""}</div>
<div class="card fitg"><div class="ch"><h2>Outages</h2><span class="sub num">${num(r.outage_count) || 0} ${lbl}</span></div>${rows || empty("None. Two failed readings in a row count as an outage.")}</div></div>`;
};
NM.clients = function () {
    if (!NM.v31()) return "";
    const r = NM.readEvery("clients", null, 30), c = list(r.clients);
    return `<div class="card fitg"><div class="ch"><h2>Connected to the shares</h2><span class="sub num">${r.loading || r.error ? "" : c.length + (c.length === 1 ? " device, " : " devices, ") + (num(r.open_files) || 0) + " open files"}</span></div>${r.loading ? loading() : r.error ? failed(r.error, { reload: "clients" }) : c.map((x) => `<div class="gr" style="--c:28px 170px 150px minmax(0,1fr) 90px"><span class="sic gly">${ico("laptop")}</span><span class="num">${esc(x.machine)}</span><span>${esc(x.user)}</span><span class="lbl">${esc((Array.isArray(x.shares) ? x.shares : []).join(", ") || "no share open")}</span><span class="r lbl">${esc(x.protocol)}</span></div>`).join("") || empty("Nobody is connected")}</div>`;
};
/* card for the dashboard */
NM.internetCard = function () {
    if (!NM.v31()) return empty("Needs NAS Agent 3.1");
    const r = NM.readEvery("internet", null, 30);
    if (r.loading) return loading();
    if (r.error) return empty(r.error);
    const o = list(r.outages)[0];
    return `<div class="stats3">${link("Router", r.now, r.day, "router")}${link("Names", r.now, r.day, "names")}${link("Internet", r.now, r.day, "internet")}</div>${strip(list(r.history))}<div class="lbl" style="margin-top:8px">${o ? `Last outage: ${at(o.from * 1000).toLocaleDateString("en-GB")} ${clock(o.from * 1000)}, ${secs(num(o.seconds) || 0)}` : "No outage"}</div>`;
};

/* ---------- web pages of containers ---------- */
/* ports of data bases, mail and the like: nothing a browser can show */
const NOWEB = new Set([21, 22, 23, 25, 53, 67, 68, 110, 111, 123, 137, 138, 139, 143, 161, 389, 445, 465, 587, 631, 636, 853, 993, 995, 1433, 1521, 1883, 2049, 3306, 3389, 3478, 5060, 5222, 5432, 5672, 6379, 6881, 8883, 9092, 11211, 22000, 21027, 27017, 41641, 51820]);
const web = (c) => (c.state !== "running" ? [] : (Array.isArray(c.ports) ? c.ports : []).map(Number).filter((p) => p > 0 && p < 65536 && !NOWEB.has(p)));
NM.openIcon = (c) => { const p = web(c)[0]; return p ? ib("ext", "Open its page, port " + p, "", { ui: "openPort", arg: p }) : ""; };
NM.openMore = (c) => { const p = web(c); return p.slice(0, 4).map((x) => bt("ext", p.length === 1 ? "Open" : "Open " + x, "", { ui: "openPort", arg: x })).join(""); };
NM.ui.openPort = async (p) => { try { await NM.call("open_port", { port: Number(p) }); } catch (e) { NM.toast("Not opened", text(e)); } };

/* ---------- snapshots of one dataset ---------- */
NM.ui.snaps = function (name) {
    const r = NM.v31() ? NM.read("snapshots", name) : { error: "Needs NAS Agent 3.1 on the server." };
    const rows = list(r.snapshots).map((s) => `<div class="gr" style="--c:minmax(0,1fr) 140px 80px"><span class="mono" title="${esc(s.name)}" style="overflow:hidden;text-overflow:ellipsis">${esc(s.name)}</span><span class="num lbl">${at(s.created * 1000).toLocaleDateString("en-GB")} ${clock(s.created * 1000)}</span><span class="r num">${fmtBytes(s.used)}</span></div>`).join("");
    layer().innerHTML = `<div class="scrim" data-ui="close"></div><aside class="drawer fitg" data-snaps="${esc(name)}" aria-label="Snapshots"><div class="dh"><div style="flex:1;min-width:0"><h2>Snapshots</h2><span class="mono lbl">${esc(name)}</span></div>${ib("x", "Close", "", { ui: "close" })}</div>${r.loading ? loading() : r.error ? failed(r.error, { reload: "snapshots", arg: name }) : `<div class="kv"><span>Number</span><span class="num">${num(r.count)}</span><span>Space only they keep</span><span class="num">at least ${fmtBytes(r.used)}</span></div><div class="gr h" style="--c:minmax(0,1fr) 140px 80px"><span>Name</span><span>Made</span><span class="r">Space</span></div><div class="scr">${rows || empty("No snapshots of this dataset")}</div>${num(r.count) > 300 ? empty("The newest 300 are shown.") : ""}`}<div style="display:flex;gap:8px">${bt("snap", "New snapshot", "", { act: "dataset.snapshot", target: name, label: "Snapshot of " + name })}</div></aside>`;
    if (r.loading) setTimeout(() => { const d = layer().querySelector("[data-snaps]"); if (d && d.dataset.snaps === name) NM.ui.snaps(name); }, 400);
};

/* ---------- notices: open problems, history, pause ---------- */
NM.ui.bell = function () {
    const v = NM.view || {}, open = NM.openIssues(), h = list(v.notices), until = num(v.paused) || 0;
    let last = "";
    const rows = h.slice(0, 80).map((n) => { const d = day(n.at), head = d === last ? "" : `<div class="day">${d}</div>`; last = d; return `${head}<div class="nt">${NM.logo(["ok", "warn", "fail", "off"].includes(n.face) ? n.face : "ok", 32)}<div class="ml2"><b>${esc(n.title)}</b><span>${esc(n.body)}</span></div><span class="lbl num">${clock(n.at)}${n.sent ? "" : '<br><span title="Quiet hours, a pause, or this kind is turned off">kept quiet</span>'}</span></div>`; }).join("");
    layer().innerHTML = `<div class="scrim" data-ui="close"></div><aside class="drawer bellp" aria-label="Notices"><div class="dh"><h2 style="flex:1">Notices</h2>${ib("x", "Close", "", { ui: "close" })}</div>
<div style="display:flex;gap:8px;flex-wrap:wrap">${until ? bt("bell", "Paused until " + clock(until) + ", turn on", "pri", { ui: "pause", arg: 0 }) : bt("pause", "Pause 1 h", "", { ui: "pause", arg: 60 }) + bt("pause", "Pause 8 h", "", { ui: "pause", arg: 480 })}${bt("bell", "Send a test", "", { ui: "testNotice" })}</div>
<div class="scr"><div class="day">Open now</div>${open.map((i) => `<div class="nt" data-issue="${esc(i.id)}">${NM.logo(i.level === "fail" ? "fail" : "warn", 32)}<div class="ml2"><b>${esc(i.title)}</b><span>${esc(NM.causeOf(i))}</span>${NM.followOf(i)}${NM.handleRow(i)}</div></div>`).join("") || `<div class="nt">${NM.logo(NM.connected() ? "ok" : "off", 32)}<div class="ml2"><b>${NM.connected() ? "No open problems" : "The server does not answer"}</b></div></div>`}${rows || `<div class="day">Sent before</div>${empty("Nothing yet. Notices from now on are kept here.")}`}</div>${h.length ? `<div>${bt("trash", "Empty the list", "", { ui: "clearNotices" })}</div>` : ""}</aside>`;
};
const notices = async (what, arg) => { try { const r = await NM.call("notices", { what, arg: arg == null ? null : arg }); if (r && NM.view) { NM.view.notices = r.notices; NM.view.paused = r.paused; } NM.draw(); return true; } catch (e) { NM.toast("Not done", text(e)); return false; } };
NM.ui.pause = async (m) => { if (await notices("pause", Number(m))) { NM.toast(Number(m) ? "Notices paused" : "Notices on again", Number(m) ? "Problems still show here and in the tray" : ""); if (layer().querySelector(".bellp")) NM.ui.bell(); } };
NM.ui.testNotice = () => notices("test");
NM.ui.clearNotices = async () => { if (await notices("clear")) NM.ui.bell(); };

NM.ui.updateLook = async () => {
    upd.state = "look";
    upd.text = "";
    NM.draw();
    try {
        const r = (await NM.call("update_check")) || { error: "The app did not answer. Try again." };
        upd.current = r.current;
        upd.newer = r.newer || "";
        upd.folder = r.folder;
        if (r.error) {
            upd.state = "bad";
            upd.text = r.error;
        } else {
            upd.state = "ready";
        }
    } catch (e) {
        upd.state = "bad";
        upd.text = text(e);
    }
    NM.draw();
};
NM.ui.updateNow = async () => {
    if (upd.state === "start" || upd.state === "gone") return;
    upd.state = "start";
    upd.text = "";
    NM.draw();
    try {
        await NM.call("update_start");
        upd.state = "gone";
        setTimeout(() => {
            if (upd.state === "gone") {
                upd.state = "ready";
                NM.draw();
            }
        }, 60000);
    } catch (e) {
        upd.state = "ready";
        upd.text = text(e);
    }
    NM.draw();
};

/* ---------- small window; its page is in quick.js ---------- */
let small = false, before = "dashboard";
async function resize(on, page) {
    if (on === small) return;
    try { await NM.call("small_window", { on }); } catch (e) { NM.toast("Window not changed", text(e)); return; }
    small = on;
    NM.ui.close();
    if (on) { before = NM.current; NM.current = "mini"; } else NM.current = NM.pages[page || before] ? page || before : "dashboard";
    root.toggleAttribute("data-mini", on);
    NM.draw();
}
NM.isSmall = () => small;
NM.ui.small = () => resize(!small);
NM.ui.big = (page) => resize(false, page);
if (T.event && T.event.listen) T.event.listen("small", () => { if (!NM.isPanel) resize(true); });

/* the same service that goes up and down many times is one line, the newest */
NM.fold = (rows) => {
    const seen = {}, out = [];
    rows.forEach((e) => {
        const m = /^(.+): (OK|WARN|FAIL) to (OK|WARN|FAIL)$/.exec(String(e.text));
        if (!m) { out.push(e); return; }
        const k = m[1];
        if (seen[k]) { seen[k].n++; seen[k].from = e.time; return; }
        seen[k] = Object.assign({}, e, { n: 1, from: e.time, to: m[3], name: k });
        out.push(seen[k]);
    });
    Object.values(seen).forEach((e) => { e.text = e.name + ({ OK: " works", WARN: " has a warning", FAIL: " does not work" })[e.to]; e.ok = e.to === "OK"; if (e.n > 1) { e.more = `Changed ${e.n} times since ${e.from}`; e.text += `, changed ${e.n} times`; } });
    return out;
};

/* ---------- report ---------- */
const stamp = () => { const d = new Date(), z = (n) => String(n).padStart(2, "0"); return `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())} ${z(d.getHours())}${z(d.getMinutes())}`; };
NM.report = function (net, up, bk) {
    const d = NM.data(), st = d.storage || {}, sys = d.system || {}, l = NM.live(), boxes = list(d.containers), issues = list(NM.view && NM.view.issues), ups = d.uptime || {}, now = new Date();
    const tr = (c, tag) => `<tr>${c.map((x) => `<${tag || "td"}>${x}</${tag || "td"}>`).join("")}</tr>`, table = (h, rows, none) => (rows.length ? `<table><thead>${tr(h, "th")}</thead><tbody>${rows.map((r) => tr(r)).join("")}</tbody></table>` : `<p>${none}</p>`);
    const run = boxes.filter((c) => c.state === "running").length, weak = boxes.filter((c) => ups[c.name] && num(ups[c.name].pct) < 100).sort((a, b) => ups[a.name].pct - ups[b.name].pct), state = NM.state();
    const news = up ? list(up.apps).filter((a) => a.upgrade && !a.ignored).map((a) => [esc(known(a.name).title), "TrueNAS app"]).concat(list(up.containers).filter((c) => c.status === "update" && !c.ignored).map((c) => [esc(known(c.name).title), "Image"])) : [];
    const wk = Date.now() - 7 * 864e5, sent = list(NM.view && NM.view.notices).filter((n) => n.at > wk);
    return `<!doctype html><html lang="en-GB"><head><meta charset="utf-8"><title>NAS report ${now.toLocaleDateString("en-GB")}</title><style>body{font:14px/1.5 "Segoe UI",Arial,sans-serif;color:#17181d;max-width:860px;margin:32px auto;padding:0 24px}header{display:flex;gap:16px;align-items:center;border-bottom:2px solid #1d2121;padding-bottom:16px}h1{font-size:24px;margin:0}h2{font-size:16px;margin:28px 0 8px}table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:6px 10px 6px 0;border-bottom:1px solid #e3e5ea;vertical-align:top}th{color:#5b6270;font-weight:600}p{margin:6px 0}.s{color:#5b6270}@media print{body{margin:0}h2{break-after:avoid}tr{break-inside:avoid}}</style></head><body><header><svg width="52" height="52" viewBox="0 0 24 24"><rect width="24" height="24" rx="5.6" fill="${state === "fail" ? "#d8382c" : state === "off" ? "#59616d" : "#1d2121"}"/><path d="M6.75 17.4V6.6L17.25 17.4V12.2" fill="none" stroke="#fff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/><circle cx="17.25" cy="6.7" r="2.35" fill="${state === "ok" ? "#3ddc84" : state === "warn" ? "#ffb224" : "#fff"}"/></svg><div><h1>NAS report</h1><div class="s">${esc(sys.hostname || "NAS")}, ${now.toLocaleDateString("en-GB")} ${clock(now)}</div></div></header>
<h2>Now</h2>${table(["Item", "Value"], [["State", WORDS[state]], ["Running since", span(sys.uptime_s)], ["System", esc(sys.version || "not known")], ["Processor", pc(l.cpu) + (num(l.temp) == null ? "" : ", " + Math.round(l.temp) + " C")], ["Memory used by programs", `${fmtBytes((l.mem || {}).used)} of ${fmtBytes((l.mem || {}).total)}`], ["Containers", `${run} of ${boxes.length} run`]], "")}
<h2>Open problems</h2>${table(["Problem", "Cause", "Since"], issues.map((i) => [esc(i.title) + (NM.handled(i) ? " (" + esc(NM.handled(i).toLowerCase()) + ")" : ""), esc(i.cause), num(i.since) ? at(i.since * 1000).toLocaleString("en-GB") : "not known"]), "None.")}
<h2>Storage</h2>${table(["Pool", "Used", "Free", "State", "Full in"], list(st.pools).map((p) => { const m = num((p.trend || {}).full_in_months); return [esc(p.name), `${fmtBytes(p.alloc)} (${pc(p.cap)})`, fmtBytes(p.free), esc(p.health), m == null ? "not known" : m > 60 ? "more than 5 years" : "about " + Math.round(m) + " months"]; }), "No pools reported.")}
<h2>Disks</h2>${table(["Disk", "Model", "Health", "Temperature", "Hours"], list(st.disks).map((x) => [esc(x.name), esc(x.model), esc(x.smart), num(x.temp) == null ? "not known" : x.temp + " C", num(x.power_on_hours) == null ? "not known" : String(x.power_on_hours)]), "No disks reported.")}
<h2>Containers that did not run all of the last 24 hours</h2>${table(["Container", "Ran", "Now"], weak.map((c) => [esc(known(c.name).title), ups[c.name].pct + " %", esc(c.state)]), "None.")}
<h2>Backups</h2>${bk ? table(["Copy", "Newest", "State"], list(bk.cloud).filter((c) => c.enabled).map((c) => [esc(c.name) + ", outside the server", c.last ? at(c.last * 1000).toLocaleString("en-GB") : "never", esc(c.state)]).concat(list(bk.copies).map((c) => [esc(c.folder), at(c.newest * 1000).toLocaleString("en-GB"), esc(c.state)])), "None found.") : "<p>Not read.</p>"}
<h2>Updates waiting</h2>${up ? table(["Name", "Kind"], news, "None.") : "<p>Not read.</p>"}
<h2>Internet, last 7 days</h2>${net && net.week ? table(["Item", "Value"], [["Name lookup worked", net.week.names == null ? "not known" : net.week.names + " %"], ["Internet reachable", net.week.internet == null ? "not known" : net.week.internet + " %"], ["Outages", String(num(net.outage_count) || 0)]], "") : "<p>Not read.</p>"}
<h2>Notices of the last 7 days</h2>${table(["When", "Notice"], sent.map((n) => [at(n.at).toLocaleString("en-GB"), esc(n.title)]), "None.")}
</body></html>`;
};
const save = async (name, body) => { try { const r = await NM.call("save_report", { name, text: body }); NM.toast("Saved in Downloads", (r && r.file) || name); } catch (e) { NM.toast("Not saved", text(e)); } };
NM.ui.report = async function () {
    if (!NM.connected()) { NM.toast("No report", "The server does not answer"); return; }
    const [net, up, bk] = await Promise.all([NM.v31() ? NM.view1("internet") : null, NM.v3() ? NM.view1("updates") : null, NM.v32() ? NM.view1("backup") : null]);
    await save(`NAS report ${stamp()}.html`, NM.report(net && !net.error ? net : null, up && !up.error ? up : null, bk && bk.ok ? bk : null));
};
/* a cell that starts like a formula gets a quote, so Excel shows it as text */
const cell = (v) => { let s = String(v == null ? "" : v); if (/^[=+\-@\t]/.test(s)) s = "'" + s; return /[",\n;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s; };
NM.csv = () => "\ufeff" + [["Name", "Title", "State", "Health", "CPU percent", "Memory MB", "Ran in 24 h percent", "Image", "Ports", "Project", "Restarts"]].concat(list(NM.data().containers).map((c) => [c.name, known(c.name).title, c.state, c.health, c.cpu, num(c.mem) == null ? "" : Math.round(num(c.mem) / 1048576), ((NM.data().uptime || {})[c.name] || {}).pct, c.image, (Array.isArray(c.ports) ? c.ports : []).join(" "), c.project, c.restarts])).map((r) => r.map(cell).join(",")).join("\r\n");
NM.ui.csv = () => save(`NAS containers ${stamp()}.csv`, NM.csv());

/* ---------- commands in the search, Ctrl K ---------- */
NM.commands = [["report", "Save a report", "Command"], ["csv", "Save the container list for Excel", "Command"], ["small", "Small window", "Command"], ["bell", "Notices", "Command"], ["customize", "Customize the look", "Command"], ["editLayout", "Edit the dashboard layout", "Command"], ["refresh", "Read everything again", "Command"]];

/* ---------- about, in Settings ---------- */
NM.about = () => {
    if (upd.state === "new") {
        upd.state = "look";
        setTimeout(NM.ui.updateLook, 0);
    }
    const ver = upd.current ? `Version ${esc(upd.current)} for Windows` : "NAS Monitor for Windows";
    let info = "";
    if (upd.state === "look") info = "Looking for a newer version";
    else if (upd.state === "ready") {
        if (upd.text) info = `<span class="t-warn">${esc(upd.text)}</span>`;
        else info = upd.newer ? `Version ${esc(upd.newer)} is ready` : upd.folder === false ? "Choose an update folder below to look for new versions" : "This is the newest version";
    }
    else if (upd.state === "start") info = "Copying the setup and checking its signature";
    else if (upd.state === "gone") info = "The setup is starting. It closes this window.";
    else if (upd.state === "bad") info = `<span class="t-warn">${esc(upd.text)}</span>`;
    return `<div class="card abt"><div class="abl">${NM.logo(NM.state(), 64)}<div><h2>NAS Monitor</h2><span class="lbl">${ver}</span><span class="lbl">NAS Agent ${esc(NM.data().agent || "not known")} on the server</span></div></div><div class="abk">${[["ok", "Everything runs"], ["warn", "Something to check"], ["fail", "A problem"], ["off", "No answer"]].map((x) => `<span>${NM.logo(x[0], 24)}${x[1]}</span>`).join("")}</div><span class="lbl" style="white-space:normal">${info}</span><div style="display:flex;gap:8px;flex-wrap:wrap">${upd.newer ? bt("dl", "Update now to " + upd.newer, "pri", { ui: "updateNow", dis: upd.state === "start" || upd.state === "gone" }) : ""}${bt("restart", "Look for an update", "", { ui: "updateLook", dis: upd.state === "look" || upd.state === "start" || upd.state === "gone" })}${bt("file", "Save a report", "", { ui: "report" })}${bt("dl", "Container list for Excel", "", { ui: "csv" })}${bt("bell", "Send a test notice", "", { ui: "testNotice" })}</div></div>`;
};
})();
