"use strict";
/* NAS Monitor 4.1: everything answers. Hover: details of that spot. Click: the full story. Handled alerts leave the state green.
   Loaded after motion.js, before boot.js. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, fmtRate, ico, bt, ib, sic, chart, loading, empty, known, IC } = NM.kit;
const $ = (id) => document.getElementById(id), root = document.documentElement, on = () => NM.motionOn && NM.motionOn();
const ease = "cubic-bezier(.2,.8,.2,1)", zoom = () => Number(getComputedStyle(root).getPropertyValue("--z")) || 1;
const clock = (s, long) => { const d = new Date(s * 1000), t = d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }); return long ? d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }) + " " + t : t; };
const ago = (s) => (num(s) == null ? "not known" : span(Math.max(0, Date.now() / 1000 - s)));
const kv = (rows) => `<div class="kv">${rows.filter(Boolean).map((r) => `<span>${r[0]}</span><span class="num">${r[1]}</span>`).join("")}</div>`;

/* ---------- handle an alert ---------- */
const issue = (id) => list(NM.view && NM.view.issues).find((i) => i.id === id);
const acts = (i) => `<div class="hact">${bt("check", "Acknowledge", "", { ui: "ack", arg: i.id })}${bt("jobs", "Later", "", { ui: "later", arg: i.id })}${bt("x", "Ignore", "", { ui: "ignore", arg: i.id })}</div>`;
const back = (i) => `<div class="hact"><span class="tag mute">${esc(NM.handled(i))}</span>${bt("bell", "Count it again", "", { ui: "unhandle", arg: i.id })}</div>`;
NM.handleRow = (i) => (NM.handled(i) ? back(i) : acts(i));
const setMute = async (id, title, until) => {
    const m = list(NM.prefs.muted).filter((x) => x.id !== id && !(num(x.until) && x.until < Date.now()));
    if (until !== null) m.push({ id, title: String(title || id).slice(0, 200), until });
    return NM.save({ muted: m });
};
const undo = (text, sub, id) => {
    NM.toast(text, sub);
    const t = $("toasts").lastElementChild;
    if (t && id) t.insertAdjacentHTML("beforeend", ` <button type="button" class="undo" data-ui="unhandle" data-arg="${esc(id)}">Undo</button>`);
};
const settle = async () => { hide(); NM.draw(); reopen(); await NM.refresh(); reopen(); };
const reopen = () => { const l = $("layer"); if (l.querySelector(".bellp")) NM.ui.bell(); };
const leave = async (id) => {
    /* the row slides away, so the eye sees what happened */
    const rows = [...document.querySelectorAll("[data-issue]")].filter((e) => e.dataset.issue === id);
    if (rows.length && on()) await Promise.all(rows.map((e) => e.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateX(24px)" }], { duration: 180, easing: ease, fill: "forwards" }).finished.catch(() => {})));
    return () => rows.forEach((e) => e.getAnimations().forEach((a) => a.cancel()));
};
NM.ui.ack = async (id) => {
    const i = issue(id);
    if (!i) return;
    const done = await leave(id), r = NM.v3() ? await NM.ask("issue.ack", id) : { ok: false, text: "Needs NAS Agent 3 on the server" };
    if (r.ok) { i.ack = true; undo("Acknowledged", "Quiet until it is solved", id); } else NM.toast("Not acknowledged", r.text);
    done();
    await settle();
};
NM.ui.ackAll = async () => {
    const open = NM.openIssues();
    let n = 0;
    for (const i of open) { const r = await NM.ask("issue.ack", i.id); if (r.ok) { i.ack = true; n++; } }
    NM.toast(n + " acknowledged", n < open.length ? open.length - n + " did not work" : "Quiet until they are solved");
    await settle();
};
NM.ui.later = (id, b) => {
    pin(b, `<b class="pt">Quiet for how long?</b><div class="hact">${[[1, "1 hour"], [8, "8 hours"], [24, "1 day"], [168, "1 week"]].map((x) => bt("jobs", x[1], "", { ui: "snoozeFor", arg: x[0] + "|" + id })).join("")}</div>`);
};
NM.ui.snoozeFor = async (arg) => {
    const k = arg.indexOf("|"), h = Number(arg.slice(0, k)), id = arg.slice(k + 1), i = issue(id), done = await leave(id);
    if (await setMute(id, i && i.title, Date.now() + h * 3600000)) undo("Quiet for " + (h === 1 ? "1 hour" : h < 24 ? h + " hours" : h === 24 ? "1 day" : "1 week"), i ? i.title : "", id);
    done();
    await settle();
};
NM.ui.ignore = async (id) => {
    const i = issue(id), done = await leave(id);
    if (await setMute(id, i && i.title, 0)) undo("Ignored", "It stays in the list below, without a warning", id);
    done();
    await settle();
};
NM.ui.unhandle = async (id) => {
    const i = issue(id);
    await setMute(id, "", null);
    if (i && (i.ack || num(i.snoozed_until))) { const r = await NM.ask("issue.unack", id); if (r.ok) { i.ack = false; i.snoozed_until = null; } else NM.toast("Not changed", r.text); }
    NM.toast("It counts again", i ? i.title : "");
    await settle();
};

/* ---------- the card that follows the mouse ---------- */
let card = null, owner = null, wait = 0, gone = 0, pinned = false, spot = null;
function hide() { clearTimeout(wait); clearTimeout(gone); if (card) { const c = card; card = null; if (on()) c.animate([{ opacity: 1 }, { opacity: 0, transform: "scale(.98)" }], { duration: 90 }).finished.then(() => c.remove(), () => c.remove()); else c.remove(); } owner = null; pinned = false; spot = null; }
NM.hidePeek = hide;
function place(el, x) {
    const r = el.getBoundingClientRect ? el.getBoundingClientRect() : el, z = zoom(), w = card.offsetWidth, h = card.offsetHeight, W = innerWidth / z, H = innerHeight / z;
    const mid = (x != null ? x : r.left + r.width / 2) / z, below = r.bottom / z + 8, over = r.top / z - h - 8, up = below + h > H - 8 && over > 8;
    card.style.left = Math.max(8, Math.min(W - w - 8, mid - w / 2)) + "px";
    card.style.top = Math.max(8, Math.min(H - h - 8, up ? over : below)) + "px";
    card.style.transformOrigin = up ? "50% 100%" : "50% 0";
}
function open(el, html, x) {
    if (!html) return;
    const fresh = !card;
    if (fresh) { card = document.createElement("div"); card.id = "peek"; card.setAttribute("role", "tooltip"); document.body.appendChild(card); }
    clearTimeout(gone);
    NM.paint(card, html, "p");
    owner = el;
    place(el, x);
    if (fresh && on()) card.animate([{ opacity: 0, transform: "translateY(4px) scale(.97)" }, { opacity: 1, transform: "none" }], { duration: 140, easing: ease });
}
function pin(el, html) { const at = el && el.isConnected ? el : document.body; hide(); open(at, html); if (card) { pinned = true; card.setAttribute("role", "dialog"); const b = card.querySelector("button"); if (b) b.focus({ preventScroll: true }); } }
NM.pin = pin;

const KEY = { cpu: ["Processor", " %", "info"], mem: ["Memory used by programs", " %", "acc"], temp: ["Temperature", " C", "ok"], gpu: ["Graphics card", " %", "d3"], rx: ["Download", "rate", "info"], tx: ["Upload", "rate", "d3"], dr: ["Disk read", "rate", "info"], dw: ["Disk write", "rate", "d3"] };
const show = (k, v) => (v == null ? "not known" : KEY[k][1] === "rate" ? fmtRate(v) : (Math.round(v * 10) / 10) + KEY[k][1]);
function facts(k) {
    const h = list(NM.points()).filter((p) => num(p[k]) != null), v = h.map((p) => num(p[k]));
    if (!v.length) return null;
    const hi = Math.max(...v), lo = Math.min(...v);
    return { hi, lo, avg: v.reduce((a, b) => a + b, 0) / v.length, at: h[v.indexOf(hi)].t, last: v[v.length - 1], h };
}
const nowOf = (k) => { const l = NM.live(), n = l.net || {}, d = l.disk || {}, m = l.mem || {}; return { cpu: num(l.cpu), mem: num(m.total) ? 100 * num(m.used) / num(m.total) : null, temp: num(l.temp), gpu: l.gpu ? num(l.gpu.util) : null, rx: num(n.rx), tx: num(n.tx), dr: num(d.read), dw: num(d.write) }[k]; };
const boxOf = (name) => list(NM.data().containers).find((c) => c.name === name);
const topBoxes = (k, n) => list(NM.data().containers).filter((c) => num(c[k])).sort((a, b) => b[k] - a[k]).slice(0, n);
const rowBox = (c, v) => `<button type="button" class="pr" data-ui="detail" data-arg="${esc(c.name)}">${sic(c.name)}<span>${esc(known(c.name).title)}</span><b class="num">${v}</b></button>`;
const PEEK = {
    metric(k) {
        const f = facts(k), now = nowOf(k), long = f && f.h.length && Date.now() / 1000 - f.h[0].t > 90000;
        const top = k === "cpu" ? topBoxes("cpu", 3).map((c) => rowBox(c, num(c.cpu).toFixed(1) + " %")) : k === "mem" ? topBoxes("mem", 3).map((c) => rowBox(c, fmtBytes(c.mem))) : [];
        return `<b class="pt">${KEY[k][0]}<em class="num">${show(k, now)}</em></b>${f ? kv([["Lowest", show(k, f.lo)], ["Average", show(k, f.avg)], ["Highest", show(k, f.hi) + ", " + clock(f.at, long)]]) : ""}${top.length ? `<div class="ps">Uses the most now</div>${top.join("")}` : ""}<div class="pf2">Click for the full chart</div>`;
    },
    box(name) {
        const c = boxOf(name);
        if (!c) return "";
        const run = c.state === "running", i = NM.issueOf(name), pct = NM.upPct(name);
        return `<div class="ph2">${sic(name)}<div><b>${esc(known(name).title)}</b><span class="lbl">${esc(known(name).sub || name)}</span></div></div>${kv([["State", `<span class="${run ? (c.health === "unhealthy" ? "t-warn" : "t-ok") : "t-fail"}">${esc(c.status || c.state)}</span>`], pct && ["Last 24 hours", "ran " + pct], run && ["Processor", num(c.cpu) == null ? "not known" : num(c.cpu).toFixed(1) + " %"], run && ["Memory", fmtBytes(c.mem)], num(c.restarts) ? ["Restarts", num(c.restarts)] : null, Array.isArray(c.ports) && c.ports.length ? ["Ports", esc(c.ports.slice(0, 5).join(", "))] : null])}${i ? `<div class="ps">${esc(i.title)}</div>${NM.handleRow(i)}` : ""}<div class="pf2">Click for log, details and actions</div>`;
    },
    issue(id) {
        const i = issue(id);
        return i ? `<b class="pt">${esc(i.title)}</b><div class="pw">${esc(NM.causeOf(i))}</div>${kv([["Open for", ago(num(i.since))], ["Found by", esc(NM.sourceOf(i))]])}${NM.followOf(i)}${NM.handleRow(i)}` : "";
    },
    state() {
        if (!NM.connected()) return `<b class="pt">No answer from the server</b><div class="pw">${esc((NM.view && NM.view.agent && NM.view.agent.error) || "")}</div>`;
        const o = NM.openIssues(), n = list(NM.view && NM.view.issues).length - o.length, b = list(NM.data().containers);
        return `<b class="pt">${o.length ? o.length + (o.length === 1 ? " thing needs you" : " things need you") : "Everything is fine"}</b>${o.slice(0, 4).map((i) => `<div class="pi" data-issue="${esc(i.id)}"><span><i class="dotc" style="background:var(--${i.level === "fail" ? "fail" : "warn"})"></i>${esc(i.title)}</span>${acts(i)}</div>`).join("")}${kv([["Containers running", b.filter((c) => c.state === "running").length + " of " + b.length], n ? ["Handled by you", String(n)] : null])}<div class="pf2">Click for all issues</div>`;
    },
    uptime() { const s = num((NM.data().system || {}).uptime_s); return s == null ? "" : `<b class="pt">Running for ${span(s)}</b>${kv([["Started", clock(Date.now() / 1000 - s, true)], ["System", esc((NM.data().system || {}).version || "not known")]])}`; },
    disk(name) {
        const d = list((NM.data().storage || {}).disks).find((x) => x.name === name);
        return d ? `<b class="pt">${esc(d.name)}<em class="num">${num(d.temp) == null ? "" : d.temp + " C"}</em></b>${kv([["Model", esc(d.model)], ["Health", esc(d.smart || "not known")], ["Power on", num(d.power_on_hours) == null ? "not known" : num(d.power_on_hours) + " h"], ["In pool", esc(d.pool || "none")]].concat(list(d.counters).filter((c) => num(c.value)).slice(0, 4).map((c) => [esc(c.name), num(c.value)])))}<div class="pf2">Click for Storage</div>` : "";
    },
    data(name) {
        const st = NM.data().storage || {}, d = list(st.datasets).find((x) => x.name === name), p = list(st.pools).find((x) => name.startsWith(x.name + "/"));
        if (!d) return "";
        const s = d.snapshots || {};
        return `<b class="pt">${esc(name)}<em class="num">${fmtBytes(d.used)}</em></b>${kv([p && num(p.size) ? ["Share of the pool", (100 * num(d.used) / num(p.size)).toFixed(1) + " %"] : null, ["Snapshots", num(s.count) || 0], num(s.newest) ? ["Newest", ago(s.newest) + " ago"] : null])}<div class="pf2">Click for its snapshots</div>`;
    },
    core(i, el) { const c = (NM.live().cores || [])[Number(i)]; return num(c) == null ? "" : `<b class="pt">Thread ${Number(i) + 1}<em class="num">${Math.round(c)} %</em></b>`; },
    event(k, el) { return `<b class="pt">${esc(el.dataset.full || "")}</b><div class="pw">${esc(el.dataset.src || "")}${el.dataset.when ? ", " + esc(el.dataset.when) : ""}</div>${el.dataset.more ? `<div class="pw">${esc(el.dataset.more)}</div>` : ""}`; },
};
/* one bar of an uptime strip or of the internet strip: which time, and what it says */
function bar(el) {
    const s = el.parentElement, all = [...s.children], i = all.indexOf(el), wide = s.classList.contains("wide"), step = wide ? 1800 : 86400 / all.length, end = Date.now() / 1000 - (all.length - 1 - i) * step;
    const w = el.classList.contains("f") ? (wide ? "Outage" : "Did not run") : el.classList.contains("w") ? (wide ? "Some readings failed" : "Ran for a part") : el.classList.contains("n") ? "No reading" : wide ? "All readings worked" : "Ran the whole time";
    const c = el.classList.contains("f") ? "t-fail" : el.classList.contains("w") ? "t-warn" : el.classList.contains("n") ? "t-mute" : "t-ok";
    return `<b class="pt ${c}">${w}</b><div class="pw num">${clock(end - step)} to ${clock(end)}</div>`;
}
const find = (t) => {
    if (!t || !t.closest) return null;
    const i = t.closest(".strip i");
    if (i) return [i, () => bar(i)];
    const p = t.closest("[data-peek]");
    if (!p) return null;
    const k = p.dataset.peek, n = k.indexOf(":"), kind = n < 0 ? k : k.slice(0, n), arg = n < 0 ? "" : k.slice(n + 1);
    return PEEK[kind] ? [p, () => PEEK[kind](arg, p)] : null;
};
document.addEventListener("pointerover", (e) => {
    if (pinned || NM.editing || e.pointerType === "touch") return;
    if (card && card.contains(e.target)) { clearTimeout(gone); return; }
    /* a small button inside a row says its own name; the row's card would cover it */
    const btn = e.target.closest && e.target.closest(".ib,.btn"), f = btn && !btn.dataset.peek ? null : find(e.target);
    if (!f) { clearTimeout(wait); if (card) { clearTimeout(gone); gone = setTimeout(hide, 220); } return; }
    if (f[0] === owner) { clearTimeout(gone); return; }
    clearTimeout(wait);
    spot = f;
    wait = setTimeout(() => { if (f[0].isConnected) open(f[0], f[1]()); }, card ? 60 : f[0].matches(".strip i") ? 60 : 320);
});
document.addEventListener("pointerleave", () => { if (!pinned) hide(); });
document.addEventListener("focusin", (e) => { if (pinned || !e.target.matches || !e.target.matches(":focus-visible") || (card && card.contains(e.target))) return; const f = e.target.dataset.peek ? find(e.target) : null; if (f) open(f[0], f[1]()); else if (card) hide(); });
document.addEventListener("pointerdown", (e) => { if (card && !card.contains(e.target) && !(owner && owner.contains && owner.contains(e.target))) hide(); }, true);
document.addEventListener("keydown", (e) => { if (e.key === "Escape") hide(); if ((e.key === "Enter" || e.key === " ") && e.target.matches && e.target.matches('[role=button][data-ui],[role=button][data-page]')) { e.preventDefault(); e.target.click(); } });
addEventListener("wheel", (e) => { if (card && !pinned && !card.contains(e.target)) hide(); }, { passive: true });
addEventListener("blur", () => { if (!pinned) hide(); });
/* a click on a row or tile closes its small card; what it opens takes over */
document.addEventListener("click", (e) => { if (card && !pinned && !card.contains(e.target)) hide(); else if (card && card.contains(e.target) && e.target.closest("[data-ui=detail]")) hide(); }, true);

/* ---------- charts: a line under the mouse, on every chart of the page at the same moment ---------- */
const over = document.createElement("div");
over.id = "cx"; over.hidden = true;
document.body.appendChild(over);
const tip = document.createElement("div");
tip.className = "cxt";
let mouse = null, crossT = null;
const spec = (svg) => NM.charts && NM.charts[svg.dataset.ch];
function at(svg, o, f) {
    /* f: 0 to 1 between the first and the last reading; back come the point on the screen and its index */
    const n = o.series[0].v.length, i = Math.max(0, Math.min(n - 1, Math.round(f * (n - 1)))), m = svg.getBoundingClientRect(), s = Math.min(m.width / o.w, m.height / o.h), ox = m.left + (m.width - o.w * s) / 2, oy = m.top + (m.height - o.h * s) / 2, sx = o.fill ? m.width / o.w : s, sy = o.fill ? m.height / o.h : s, X = o.fill ? m.left : ox, Y = o.fill ? m.top : oy;
    const L = o.L == null ? 38 : o.L, R = o.R == null ? 8 : o.R, T = o.T == null ? 8 : o.T, B = o.B == null ? 22 : o.B, H = o.h - T - B;
    return { i, x: X + (L + (n > 1 ? i / (n - 1) : 0) * (o.w - L - R)) * sx, top: Y + T * sy, bottom: Y + (T + H) * sy, y: (v) => Y + (T + H - ((v - o.min) / ((o.max - o.min) || 1)) * H) * sy, left: X + L * sx, right: X + (o.w - R) * sx };
}
function cross() {
    if (!mouse) { over.hidden = true; return; }
    const el = document.elementFromPoint(mouse.x, mouse.y), svg = el && el.closest && (el.closest("svg[data-ch]") || (el.closest(".tile") && el.closest(".tile").querySelector("svg[data-ch]")));
    const o = svg && spec(svg);
    if (!o || NM.editing) { over.hidden = true; return; }
    const edge = at(svg, o, 0), f = (mouse.x - edge.left) / Math.max(1, edge.right - edge.left);
    if (f < -.03 || f > 1.03) { over.hidden = true; return; }
    const z = zoom(), px = (v) => (v / z).toFixed(1) + "px";
    let html = "", main = null;
    document.querySelectorAll("#main svg[data-ch],#layer svg[data-ch]").forEach((s) => {
        const q = spec(s);
        if (!q || !q.t || (s !== svg && (q.t.length !== (o.t || []).length || q.t[0] !== o.t[0] || (s.closest("#layer") ? !svg.closest("#layer") : svg.closest("#layer"))))) return;
        const p = at(s, q, f), r = s.getBoundingClientRect(), box = $("main").getBoundingClientRect();
        if (!s.closest("#layer") && (r.bottom < box.top || r.top > box.bottom || p.top < box.top)) return;
        html += `<i class="cl" style="left:${px(p.x)};top:${px(p.top)};height:${px(p.bottom - p.top)}"></i>` + q.series.map((e) => `<i class="cd f-${e.cls}" style="left:${px(p.x)};top:${px(p.y(num(e.v[p.i]) || 0))}"></i>`).join("");
        if (s === svg) main = p;
    });
    if (!main) { over.hidden = true; return; }
    const t = crossT = o.t[main.i], long = Date.now() / 1000 - o.t[0] > 90000;
    over.innerHTML = html;
    over.appendChild(tip);
    tip.innerHTML = `<span class="lbl num">${clock(t, long)}</span>${o.series.map((e) => `<div><i class="dotc c-${e.cls}"></i>${e.n ? esc(e.n) + " " : ""}<b class="num">${esc((o.tip || o.fmt)(e.v[main.i]))}</b></div>`).join("")}`;
    over.hidden = false;
    const w = tip.offsetWidth, x = main.x / z;
    tip.style.left = (x + w + 20 > innerWidth / z ? x - w - 12 : x + 12) + "px";
    const tile = svg.closest(".tile");
    tip.style.top = Math.max(6, tile ? tile.getBoundingClientRect().top / z - tip.offsetHeight - 6 : main.top / z) + "px";
}
let frame = 0;
const ask = () => { if (!frame) frame = requestAnimationFrame(() => { frame = 0; cross(); }); };
document.addEventListener("pointermove", (e) => { mouse = { x: e.clientX, y: e.clientY }; ask(); });
document.addEventListener("pointerleave", () => { mouse = null; ask(); });
document.addEventListener("scroll", () => ask(), true);

/* ---------- the full story of one reading ---------- */
let metric = null, picked = null, aim = null;
/* a click on a chart asks what happened at that moment */
document.addEventListener("click", (e) => {
    const s = e.target.closest && e.target.closest("svg.chart[data-ch]");
    aim = s && !NM.editing && !over.hidden ? crossT : null;
    if (!aim) return;
    if (s.closest("#layer")) { if (metric) { picked = aim; NM.paint($("layer"), story(), "metric"); } }
    else if (!s.closest("[data-ui=metric]") && s.closest(".dc-network")) NM.ui.metric("rx");
}, true);
const around = () => { const h = list(NM.points()), w = h.length > 1 ? num(h[h.length - 1].t) - num(h[0].t) : 3600; return w < 7200 ? 5 : w < 172800 ? 20 : w < 7e5 ? 60 : 360; };
const PAIR = { rx: ["rx", "tx"], tx: ["rx", "tx"], dr: ["dr", "dw"], dw: ["dr", "dw"] }, TITLE = { rx: "Network", tx: "Network", dr: "Disk activity", dw: "Disk activity" };
function story() {
    const k = metric, keys = PAIR[k] || [k], h = list(NM.points()), rate = KEY[k][1] === "rate";
    const vals = keys.map((x) => h.map((p) => num(p[x]) || 0)), all = [].concat(...vals), hi = rate ? Math.max(1, ...all) * 1.1 : k === "temp" ? Math.max(10, ...all) * 1.15 : 100;
    const pic = h.length < 2 ? empty("No history yet") : chart({ w: 548, h: 230, L: 62, min: 0, max: hi, ticks: [0, hi / 4, hi / 2, hi * 3 / 4, hi], fmt: rate ? (v) => fmtBytes(v) : (v) => Math.round(v) + KEY[k][1], tip: (v) => show(k, num(v)), t: h.map((p) => num(p.t)), xl: NM.axis(h, 5), series: keys.map((x, i) => ({ v: vals[i], cls: KEY[x][2], area: i === 0, n: keys.length > 1 ? KEY[x][0] : "" })) });
    const f = keys.map((x) => [x, facts(x)]), long = h.length && Date.now() / 1000 - h[0].t > 90000;
    const r = NM.v31 && NM.v31() && (k === "cpu" || k === "mem" || k === "temp" || k === "gpu") ? NM.readEvery("performance", null, 5) : null;
    let more = "";
    if (k === "cpu" || k === "mem") more = `<h3>Uses the most now</h3><div>${topBoxes(k, 8).map((c) => rowBox(c, k === "cpu" ? num(c.cpu).toFixed(1) + " %" : fmtBytes(c.mem))).join("") || empty("No containers reported")}</div>`;
    if (k === "temp") more = `<h3>All sensors</h3>${r && r.temps ? kv(list(r.temps).map((t) => [esc(t.label || t.chip), t.c + " C" + (num(t.limit) ? " of " + Math.round(t.limit) : "")])) : r && r.loading ? loading() : empty("Needs NAS Agent 3.1")}`;
    if (k === "gpu") { const g = NM.live().gpu; more = `<h3>Now</h3>${g ? kv([["Memory", fmtBytes(g.mem_used) + " of " + fmtBytes(g.mem_total)], ["Temperature", num(g.temp) == null ? "not known" : g.temp + " C"]].concat(r ? list(r.gpu_apps).map((a) => [esc(a.container ? known(a.container).title : a.name), fmtBytes(a.mem)]) : [])) : empty("No graphics card found")}`; }
    if (k === "rx" || k === "tx") more = `<div>${bt("net", "Internet and connections", "", { page: "network" })}</div>`;
    return `<div class="scrim" data-ui="close"></div><aside class="drawer story" data-metric="${k}" aria-label="${TITLE[k] || KEY[k][0]}"><div class="dh"><h2 style="flex:1">${TITLE[k] || KEY[k][0]}</h2>${NM.rangeSeg()}${ib("x", "Close", "", { ui: "close" })}</div>
<div class="figs">${keys.map((x) => `<div><div class="big num">${show(x, nowOf(x))}</div><div class="lbl">${keys.length > 1 ? KEY[x][0] : "Now"}</div></div>`).join("")}</div>${pic}${picked ? NM.momentPart(picked, around(), k) : `<p class="lbl why2">Click the line to see what happened at that moment.</p>`}
<div class="stats3">${f.map(([x, q]) => (q ? [["Lowest", show(x, q.lo), ""], ["Average", show(x, q.avg), ""], ["Highest", show(x, q.hi), clock(q.at, long)]].map((s) => `<div class="stat3"><span class="lbl">${s[0]}${keys.length > 1 ? " " + KEY[x][0].toLowerCase() : ""}</span><b class="num">${s[1]}</b><span class="lbl num">${s[2]}</span></div>`).join("") : "")).join("")}</div>${more}</aside>`;
}
NM.ui.metric = (k) => { if (!KEY[k]) return; hide(); metric = k; picked = aim; aim = null; const l = $("layer"); l.dataset.k = ""; NM.paint(l, story(), "metric"); grow(l); };

/* ---------- a second click, said clearly at the button ---------- */
const run = NM.run, ASK = { "container.restart": "Restart", "container.stop": "Stop", "pool.scrub": "Start", "dataset.snapshot": "Make", "update.app": "Update", "update.container": "Update", "disk.long": "Start", "update.all": "Update all", "app.stop": "Stop" };
const WHY = { "container.restart": "It is away for some seconds.", "container.stop": "It stays off until you start it.", "pool.scrub": "Reads the whole pool. The server is slower meanwhile.", "disk.long": "Takes hours. The disk keeps working.", "update.app": "TrueNAS downloads the new version and restarts it.", "update.container": "Downloads the new version and restarts it.", "update.all": "A snapshot of the app folders first, then one after the other. An image that does not run goes back to the old one.", "app.stop": "It stays off until you start it." };
let last = null;
document.addEventListener("click", (e) => { const b = e.target.closest && e.target.closest("[data-act]"); if (b) last = b; }, true);
NM.run = async (action, target, label) => {
    const b = last, sure = b && card && card.contains(b);
    last = null;
    if (ASK[action] && !sure && b && !NM.isArmed(action, target)) {
        run(action, target, label);
        const t = $("toasts").lastElementChild;
        if (t) t.remove();
        pin(b, `<b class="pt">${esc(label)}?</b>${WHY[action] ? `<div class="pw">${WHY[action]}</div>` : ""}<div class="hact">${bt("check", "Yes, " + ASK[action].toLowerCase(), "pri", { act: action, target, label })}${bt("x", "No", "", { ui: "noPeek" })}</div>`);
        return;
    }
    if (ASK[action] && !NM.isArmed(action, target)) run(action, target, label), $("toasts").lastElementChild && $("toasts").lastElementChild.remove();
    if (card) hide();
    if (b && b.isConnected && !sure) b.classList.add("wait");
    try { await run(action, target, label); } finally { document.querySelectorAll(".wait").forEach((x) => x.classList.remove("wait")); }
};
NM.ui.noPeek = hide;

/* ---------- motion: pages arrive, charts draw themselves, new values are felt ---------- */
function grow(box) {
    if (!on()) return;
    box.querySelectorAll("svg.chart,svg.spk").forEach((s) => s.animate([{ clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0 0 0 0)" }], { duration: 650, easing: ease }));
    box.querySelectorAll(".meter b,.stack b").forEach((b) => b.animate([{ transform: "scaleX(0)", transformOrigin: "0 50%" }, { transform: "none", transformOrigin: "0 50%" }], { duration: 520, easing: ease }));
    box.querySelectorAll(".cores b").forEach((b, i) => b.animate([{ transform: "scaleY(0)", transformOrigin: "50% 100%" }, { transform: "none", transformOrigin: "50% 100%" }], { duration: 420, delay: i * 25, easing: ease, fill: "backwards" }));
}
function arrive() {
    if (!on() || NM.editing) return;
    const m = $("main");
    [...m.querySelectorAll(".card,.qa,.toolbar")].filter((e) => !e.parentElement.closest(".card")).slice(0, 14).forEach((e, i) => e.animate([{ opacity: 0, transform: "translateY(12px)" }, { opacity: 1, transform: "none" }], { duration: 280, delay: i * 32, easing: ease, fill: "backwards" }));
    grow(m);
}
const draw = NM.draw, go = NM.show;
let seen = "", first = true;
const values = () => [...document.querySelectorAll("#main .big")].map((e) => e.textContent);
NM.draw = function () {
    const page = NM.current, before = page === seen ? values() : null;
    draw();
    seen = page;
    if (before && on()) { const now = [...document.querySelectorAll("#main .big")]; if (now.length === before.length) now.forEach((e, i) => { if (e.textContent !== before[i]) e.animate([{ opacity: .45, transform: "translateY(2px)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: ease }); }); }
    if (first && NM.view) { first = false; arrive(); }
    if (metric) { const l = $("layer"); if (l.querySelector("[data-metric]")) NM.paint(l, story(), "metric"); else metric = null; }
    /* what the card talks about may be painted new or gone */
    if (card && !pinned) { if (!owner || !owner.isConnected) hide(); else if (spot) { const h = spot[1](); if (h) NM.paint(card, h, "p"); } }
    ask();
};
NM.show = function (name) { const from = NM.current; hide(); metric = null; go(name); if (NM.current !== from) arrive(); };
const edit = NM.ui.editLayout;
NM.ui.editLayout = () => { hide(); edit(); document.querySelectorAll("#main .card").forEach((e) => e.getAnimations().forEach((a) => a.cancel())); };
const close = NM.ui.close;
NM.ui.close = () => { metric = null; hide(); close(); };
})();
