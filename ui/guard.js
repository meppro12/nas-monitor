"use strict";
/* NAS Monitor 4.3: backups, what happened at a moment, your own limits, automatic restart. Needs NAS Agent 3.2. Loaded after follow.js. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, ico, bt, ib, sic, loading, empty, failed, known } = NM.kit;
const layer = () => document.getElementById("layer");
const day = (s) => new Date(s * 1000).toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }), clock = (s) => new Date(s * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
const ago = (s) => (num(s) == null ? "never" : span(Math.max(0, Date.now() / 1000 - num(s))) + " ago");
NM.v32 = () => { const v = String(NM.data().agent || "0").split(".").map(Number); return v[0] > 3 || (v[0] === 3 && (v[1] || 0) >= 2); };
const old = "Needs NAS Agent 3.2 on the server.";
const set = () => NM.data().settings || {};

/* ---------- backups ---------- */
const TAG = { ok: ["ok", "Good"], old: ["fail", "Too old"], failed: ["fail", "Failed"], never: ["fail", "Never ran"], empty: ["fail", "Empty"], small: ["warn", "Much smaller"], running: ["info", "Running"], off: ["mute", "Off"], none: ["warn", "None"] };
const tag = (s) => { const t = TAG[s] || ["mute", "Not known"]; return `<span class="tag ${t[0]}">${t[1]}</span>`; };
/* does a copy to the cloud take this folder: all of it, a part, or nothing */
const under = (a, b) => (a + "/").startsWith(b.replace(/\/+$/, "") + "/");
NM.outside = (r, name) => {
    const on = list(r.cloud).filter((c) => c.enabled && c.direction !== "PULL" && c.path), path = "/mnt/" + name;
    return on.some((c) => under(path, String(c.path))) ? "all" : on.some((c) => under(String(c.path), path)) ? "part" : "no";
};
NM.backupFacts = (r) => {
    const cloud = list(r.cloud).filter((c) => c.enabled), copies = list(r.copies), sets = list(r.datasets);
    const last = Math.max(0, ...cloud.filter((c) => c.state === "ok").map((c) => num(c.last) || 0)), snap = Math.max(0, ...sets.map((d) => num(d.newest) || 0));
    const bad = cloud.filter((c) => ["failed", "old", "never"].includes(c.state)).length + copies.filter((c) => ["old", "empty"].includes(c.state)).length;
    return { cloud, copies, sets, last, snap, bad, good: copies.filter((c) => c.state === "ok" || c.state === "small").length };
};
const short = (p) => String(p || "").replace(/^\/mnt\/data\//, "");
NM.page("backups", function () {
    const r = NM.v32() ? NM.readEvery("backup", null, 300) : { error: old };
    const head = (x) => `<div class="toolbar"><h1>Backups</h1>${x || ""}<span class="sp"></span>${r.t ? `<span class="lbl">Read ${ago(r.t)}</span>` : ""}${bt("restart", "Read again", "", { ui: "backupAgain" })}</div>`;
    if (!NM.connected()) return head() + `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;
    if (r.loading) return head() + `<div class="card">${loading()}</div>`;
    if (r.error) return head() + `<div class="card">${NM.v32() ? failed(r.error, { reload: "backup" }) : empty(r.error)}</div>`;
    const f = NM.backupFacts(r), one = list(r.single_disk);
    const c1 = 'style="--c:minmax(0,1fr) 170px 120px"', c2 = 'style="--c:minmax(0,1.4fr) 170px 100px 130px 110px"', c3 = 'style="--c:minmax(0,1.4fr) 100px 170px 90px 170px"';
    const every = (h) => (h < 36 ? "Every day" : h < 24 * 10 ? `Every ${Math.round(h / 24)} days` : `Every ${Math.round(h / 168)} weeks`);
    const cloud = list(r.cloud).map((c) => `<div class="gr" ${c1}><span class="nm2"><b>${esc(c.name)}</b><span class="mono">${esc(c.path)}</span></span><span class="num lbl">${c.last ? ago(c.last) : "never"}</span><span class="r">${tag(c.state)}</span></div>${c.error && c.state === "failed" ? `<p class="lbl why2">${esc(c.error)}</p>` : ""}`).concat(list(r.replication).map((c) => `<div class="gr" ${c1}><span>${esc(c.name)}</span><span class="num lbl">${c.last ? ago(c.last) : "never"}</span><span class="r">${tag(c.state)}</span></div>`)).join("");
    const copies = f.copies.map((c) => `<div class="gr" ${c2}><span class="nm2"><b>${esc(short(c.folder))}</b><span class="mono" title="${esc(c.name)}">${esc(c.name)}</span></span><span class="num">${ago(c.newest)}</span><span class="r num">${fmtBytes(c.size)}</span><span class="lbl">${every(num(c.every_h) || 24)}</span><span class="r">${tag(c.state)}</span></div>`).join("");
    const OUT = { all: '<span class="tag ok">Copied outside</span>', part: '<span class="tag warn">Only a part</span>', no: '<span class="tag mute">Only on this server</span>' };
    const sets = f.sets.slice().sort((a, b) => (num(b.used) || 0) - (num(a.used) || 0)).map((d) => `<div class="gr go" ${c3} data-ui="snaps" data-arg="${esc(d.name)}" role="button" tabindex="0"><span>${esc(d.name)}</span><span class="r num">${fmtBytes(d.used)}</span><span class="num ${d.state === "ok" ? "" : "t-warn"}">${d.newest ? ago(d.newest) : "no snapshot"}</span><span class="r num">${num(d.count) || 0}</span><span class="r">${OUT[NM.outside(r, d.name)]}</span></div>`).join("");
    const chip = f.bad ? `<span class="tag fail">${f.bad} ${f.bad === 1 ? "needs" : "need"} you</span>` : '<span class="tag ok">No faults</span>';
    return `${head(chip)}<div class="stats3 bk3"><div class="stat3"><span class="lbl">Newest copy outside the server</span><b class="num ${f.last ? "" : "t-fail"}">${f.last ? ago(f.last) : "None"}</b><span class="lbl">${f.cloud.length} task${f.cloud.length === 1 ? "" : "s"} switched on</span></div><div class="stat3"><span class="lbl">Dated copies on the server</span><b class="num">${f.good} of ${f.copies.length}</b><span class="lbl">are up to date</span></div><div class="stat3"><span class="lbl">Newest snapshot</span><b class="num">${f.snap ? ago(f.snap) : "None"}</b><span class="lbl">${f.sets.filter((d) => d.state === "ok").length} of ${f.sets.length} folders have one from the last 2 days</span></div></div>
${one.length ? `<div class="card warnc">${ico("alert")}<div><b>${one.map((x) => `Pool ${esc(x.pool)} is on one disk${Array.isArray(x.disks) && x.disks.length ? " (" + esc(x.disks.join(", ")) + ")" : ""}`).join(", ")}</b><span>If it breaks, everything on it is lost, snapshots and dated copies too. Only what is copied outside the server stays.</span></div></div>` : ""}
<div class="card fitg"><div class="ch"><h2>Copies outside the server</h2></div>${cloud || empty("No task copies anything outside this server")}</div>
<div class="card"><div class="ch"><h2>Dated copies on the server</h2><span class="sub">Found by their files, in the backup folders</span></div>${copies ? `<div class="gr h" ${c2}><span>Folder</span><span>Newest</span><span class="r">Size</span><span>Usual pace</span><span></span></div>${copies}` : empty("None found")}</div>
<div class="card"><div class="ch"><h2>Your folders</h2><span class="sub">Click one for its snapshots</span></div>${sets ? `<div class="gr h" ${c3}><span>Folder</span><span class="r">Size</span><span>Newest snapshot</span><span class="r">Snapshots</span><span></span></div>${sets}` : empty("None reported")}<p class="lbl why2">Copies that another program makes, on a laptop for example, are not seen here.</p></div>`;
});
NM.ui.backupAgain = () => { NM.read("backup", "again", true); setTimeout(() => NM.forget("backup"), 2500); NM.toast("Reading the backups again", ""); };
NM.backupCard = function () {
    if (!NM.v32()) return empty(old);
    const r = NM.readEvery("backup", null, 300);
    if (r.loading) return loading();
    if (r.error) return empty(r.error);
    const f = NM.backupFacts(r), row = (n, v, bad) => `<div class="mini"><span class="ml"><b>${n}</b></span><span class="num ${bad ? "t-fail" : ""}">${v}</span></div>`;
    return row("Copy outside the server", f.last ? ago(f.last) : "none", !f.last) + row("Dated copies up to date", `${f.good} of ${f.copies.length}`, f.good < f.copies.length) + row("Newest snapshot", f.snap ? ago(f.snap) : "none", !f.snap);
};

/* ---------- what happened around a moment ---------- */
const rowTop = (x, v) => `<button type="button" class="pr" data-ui="detail" data-arg="${esc(x.name)}">${sic(x.name)}<span>${esc(known(x.name).title)}</span><b class="num">${v}</b></button>`;
/* "ix-immich-1 started" in the words of the app */
const names = (t) => { const m = /^(\S+) (started|ended.*|was .*|ran out of memory)$/.exec(t); return m ? known(m[1]).title + " " + m[2] : t; };
/* container by container is noise when a whole app restarts: same words in the same minute become one line */
const pack = (ev) => {
    const out = [];
    ev.forEach((e) => {
        const text = names(String(e.text)), p = out[out.length - 1], m = /^\S+ (started|was created|was removed|was stopped|ended)$/.test(String(e.text)) ? /^(.+) (started|was created|was removed|was stopped|ended)$/.exec(text) : null;
        if (p && m && p.verb === m[2] && Math.abs(p.t - e.t) <= 60) { if (!p.who.includes(m[1])) p.who.push(m[1]); return; }
        out.push(m ? { t: e.t, kind: e.kind, verb: m[2], who: [m[1]] } : { t: e.t, kind: e.kind, text });
    });
    return out.map((e) => (e.verb ? Object.assign(e, { text: (e.who.length > 4 ? e.who.slice(0, 3).join(", ") + ` and ${e.who.length - 3} more` : e.who.join(", ")) + " " + e.verb }) : e));
};
NM.momentPart = (t, minutes, mark) => {
    if (!t) return "";
    const title = `<h3>What happened around ${clock(t)}${Date.now() / 1000 - t > 86400 ? ", " + day(t) : ""}</h3>`;
    if (!NM.v32()) return title + empty(old);
    const r = NM.read("moment", Math.round(t) + "|" + minutes);
    if (r.loading) return title + loading();
    if (r.error) return title + failed(r.error, { reload: "moment", arg: Math.round(t) + "|" + minutes });
    const ev = pack(list(r.events));
    const rows = ev.slice(0, 60).map((e) => `<div class="mo"><span class="lbl num">${minutes > 720 || new Date(e.t * 1000).toDateString() !== new Date(t * 1000).toDateString() ? day(e.t) + " " : ""}${clock(e.t)}</span><i class="dotc" style="background:var(--${e.kind === "fail" ? "fail" : e.kind === "ok" ? "ok" : "border-strong"})"></i><span>${esc(e.text)}</span></div>`).join("");
    const late = num(r.since) && r.since > r.from ? `<p class="lbl why2">Containers are watched since ${day(r.since)} ${clock(r.since)}. Before that only jobs and actions are known.</p>` : "";
    const top = (mark !== "mem" && list(r.cpu).length ? `<div><span class="lbl">Used most processor</span>${list(r.cpu).map((x) => rowTop(x, Math.round(x.v) + " %")).join("")}</div>` : "") + (mark !== "cpu" && list(r.mem).length ? `<div><span class="lbl">Used most memory</span>${list(r.mem).map((x) => rowTop(x, fmtBytes(x.v))).join("")}</div>` : "");
    return `${title}${top ? `<div class="mtop">${top}</div>` : ""}<div class="mos">${rows || empty(`Nothing started, stopped or ran from ${clock(r.from)} to ${clock(r.to)}.`)}</div>${late}`;
};
let mom = null;
const WIN = [[10, "10 min"], [60, "1 h"], [360, "6 h"]];
const momBox = () => `<div class="scrim" data-ui="close"></div><aside class="drawer story" data-moment="1" aria-label="What changed"><div class="dh"><div style="flex:1;min-width:0"><h2>What changed</h2><span class="lbl">${esc(mom.title)}</span></div><div class="seg" role="group" aria-label="Time before and after">${WIN.map((w) => `<button type="button" class="${w[0] === mom.m ? "on" : ""}" aria-pressed="${w[0] === mom.m}" data-ui="momentWin" data-arg="${w[0]}">${w[1]}</button>`).join("")}</div>${ib("x", "Close", "", { ui: "close" })}</div>${NM.momentPart(mom.t, mom.m)}</aside>`;
const momShow = () => NM.paint(layer(), momBox(), "moment");
NM.ui.changed = (id) => { const i = list(NM.view && NM.view.issues).find((x) => x.id === id); if (!i || !num(i.since)) return; if (NM.hidePeek) NM.hidePeek(); mom = { t: num(i.since), m: 10, title: i.title + ", first seen " + clock(i.since) }; momShow(); };
NM.ui.momentWin = (m) => { mom.m = Number(m); momShow(); };
NM.changedBtn = (i) => (NM.v32() && num(i.since) ? bt("jobs", "What changed?", "", { ui: "changed", arg: i.id }) : "");

/* an open drawer keeps up with the server */
const draw = NM.draw;
NM.draw = function () {
    draw();
    const l = layer();
    if (l.querySelector("[data-moment]")) momShow();
    const d = l.querySelector("aside.drawer[data-name]");
    if (d && !d.contains(document.activeElement && /^(INPUT)$/.test(document.activeElement.tagName) ? document.activeElement : null)) NM.ui.detail(d.dataset.name);
};

/* ---------- your limits ---------- */
const F = [["gTemp", "temp", "Processor heat", "C, 0 is off", 40, 110, 1], ["gCpu", "cpu", "Processor use", "Percent, 0 is off", 20, 100, 1], ["gMin", "minutes", "For how long", "Minutes above the limit before it counts", 1, 120, 1], ["gRam", "ram", "Memory that must stay free", "GB", 0.2, 64, 0.1], ["gPool", "pool", "Pool in use", "Percent. Above 92 it always counts", 50, 99, 1]];
NM.limitsCard = () => {
    if (!NM.v32()) return `<div class="card"><div class="ch"><h2>Your limits</h2></div>${empty(old)}</div>`;
    const l = set().limits || {}, box = Object.entries(l.box || {}), heal = Array.isArray(set().heal) ? set().heal : [];
    const line = (n, w, ui, arg) => `<div class="mini"><span class="ml"><b>${esc(known(n).title)}</b><small>${w}</small></span>${bt("x", "Remove", "", { ui, arg })}</div>`;
    return `<div class="card"><div class="ch"><h2>Your limits</h2><span class="sub">An alert comes when one is passed</span></div><div class="set">${F.map((f) => `<label for="${f[0]}">${f[2]}<small>${f[3]}</small></label><input id="${f[0]}" type="number" min="0" max="${f[5]}" step="${f[6]}" value="${esc(l[f[1]])}">`).join("")}</div>${box.map((b) => line(b[0], `Warns above ${b[1]} GB of memory`, "boxLimitOff", b[0])).join("")}</div>
<div class="card"><div class="ch"><h2>Starts again by itself</h2></div>${heal.map((n) => line(n, "At most 3 times in an hour, then you get an alert", "healOff", n)).join("") || empty("No container yet. Open one on the Containers page and switch it on there.")}</div>`;
};
NM.saveLimits = async () => {
    const l = set().limits || {}, ch = F.map((f) => [f, document.getElementById(f[0])]).filter((x) => x[1] && x[1].value !== "" && Number(x[1].value) !== Number(l[x[0][1]]));
    if (!ch.length) return true;
    const low = ch.find(([f, e]) => { const v = Number(e.value); return !(v >= f[4] && v <= f[5]) && !(v === 0 && f[1] !== "minutes"); });
    if (low) { NM.toast("Limits not saved", `${low[0][2]}: from ${low[0][4]} to ${low[0][5]}`); return false; }
    const r = await NM.ask("limits.set", ch.map(([f, e]) => f[1] + "=" + Number(e.value)).join(";"));
    if (!r.ok) NM.toast("Limits not saved", r.text); else await NM.refresh();
    return r.ok;
};
const send = async (action, arg) => { const r = await NM.ask(action, arg); NM.toast(r.ok ? "Saved" : "Not saved", r.text); await NM.refresh(); };
NM.ui.healOff = (n) => send("heal.set", n + "|off");
NM.ui.boxLimitOff = (n) => send("limit.box", n + "|0");
NM.ui.boxLimit = (n) => { const e = document.getElementById("gBox"), v = Number(e && e.value); if (!(v >= 0) || v >= 1000) { NM.toast("Not saved", "Write a number of GB"); return; } e.blur(); send("limit.box", n + "|" + v); };
document.addEventListener("change", (e) => { if (e.target.id === "gHeal") { const n = e.target.dataset.name, on = e.target.checked; e.target.blur(); send("heal.set", n + (on ? "|on" : "|off")); } });
/* in the panel of a container */
NM.boxGuard = (c) => {
    if (!NM.v32()) return "";
    const l = (set().limits || {}).box || {}, on = Array.isArray(set().heal) && set().heal.includes(c.name);
    return `<div class="set bg"><label for="gHeal">Start again by itself<small>When it fails for 90 seconds. At most 3 times in an hour. A stop by you is respected.</small></label><input id="gHeal" type="checkbox" data-name="${esc(c.name)}" ${on ? "checked" : ""}><label for="gBox">Warn above<small>GB of memory. 0 is off.</small></label><span class="inl"><input id="gBox" type="number" min="0" max="999" step="0.1" value="${num(l[c.name]) || 0}">${bt("check", "Save", "", { ui: "boxLimit", arg: c.name })}</span></div>`;
};
/* TrueNAS works on an app: said, so a missing container is not a riddle */
NM.workTag = () => list(NM.data().truenas_work).map((w) => `<span class="tag info" title="${esc(w.step)}"><i class="spin2 sm"></i> ${esc(w.text)}${num(w.percent) == null ? "" : ", " + Math.round(num(w.percent)) + " %"}</span>`).join("");
})();
