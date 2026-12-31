"use strict";
/* What NAS Agent 3.0 adds: updates, clean up, remove, disk tests, uptime, longer history, tasks. Loaded before the pages. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, ico, bt, ib, sic, loading, empty, failed, known, IC } = NM.kit;
const layer = () => document.getElementById("layer");
const day = (t) => (num(t) == null ? "not known" : new Date(num(t) * 1000).toLocaleDateString("en-GB"));
const ago = (t) => (num(t) == null ? "never" : span(Math.max(0, Date.now() / 1000 - num(t))) + " ago");
NM.v3 = () => (parseInt(String(NM.data().agent || "0"), 10) || 0) >= 3;

/* ---------- uptime bars and time range ---------- */
NM.bars = (name) => {
    const u = (NM.data().uptime || {})[name];
    if (!u || !u.bars) return "";
    return `<span class="strip">${String(u.bars).split("").map((c) => `<i class="${c === "f" || c === "w" ? c : c === "-" ? "n" : ""}"></i>`).join("")}</span>`;
};
NM.upPct = (name) => { const u = (NM.data().uptime || {})[name]; return u && num(u.pct) != null ? num(u.pct) + " %" : ""; };
let range = "1h";
NM.ui.range = (r) => { range = r; NM.draw(); };
NM.rangeSeg = () => (NM.v3() ? `<div class="seg" role="group" aria-label="Time range">${["1h", "24h", "7d", "30d"].map((r) => `<button type="button" class="${r === range ? "on" : ""}" aria-pressed="${r === range}" data-ui="range" data-arg="${r}">${r.replace("h", " h").replace("d", " d")}</button>`).join("")}</div>` : '<span class="lbl">Last hour</span>');
NM.points = () => {
    if (range === "1h" || !NM.v3()) return list(NM.history());
    return list(NM.readEvery("range", range, range === "24h" ? 60 : 300).points);
};
/* the real age of the oldest point: a new agent has not 30 days yet, so the chart never says it has */
NM.axis = (h, n) => {
    const a = h.length ? num(h[0].t) : null, b = h.length ? num(h[h.length - 1].t) : null;
    if (a == null || b == null) return Array.from({ length: n }, () => "");
    return Array.from({ length: n }, (_, i) => { const s = (b - a) * (1 - i / (n - 1)); return i === n - 1 ? "Now" : s < 5400 ? Math.round(s / 60) + " min" : s < 172800 ? Math.round(s / 3600) + " h" : Math.round(s / 86400) + " d"; });
};

/* ---------- long tasks ---------- */
let tasks = [], shut = 0;
function bar() {
    let el = document.getElementById("taskbar");
    const t = tasks[0], show = t && (t.state === "running" || (t.id !== shut && Date.now() / 1000 - (num(t.end) || 0) < 600));
    if (!show) { if (el) el.remove(); return; }
    if (!el) { el = document.createElement("div"); el.id = "taskbar"; el.setAttribute("role", "status"); document.body.appendChild(el); }
    const cls = t.state === "failed" ? "fail" : t.state === "done" ? "ok" : "info";
    NM.paint(el, `<span class="ei ${cls}">${t.state === "running" ? '<i class="spin"></i>' : ico(t.state === "done" ? "check" : "alert")}</span><span class="tt"><b>${esc(t.title)}${t.state === "done" ? ": done" : t.state === "failed" ? ": did not work" : ""}</b><span>${esc(t.step)}</span></span>${t.state === "running" ? "" : ib("x", "Close", "", { ui: "taskShut", arg: t.id })}`, "t");
}
NM.ui.taskShut = (id) => { shut = Number(id); bar(); };
NM.setTasks = (next) => {
    if (!Array.isArray(next)) return;
    const ended = next.some((t) => t.state !== "running" && tasks.some((o) => o.id === t.id && o.state === "running"));
    tasks = next;
    bar();
    if (ended) { ["updates", "apps", "cleanup", "backup"].forEach((k) => NM.forget(k)); NM.refresh(); }
};
const busy = () => tasks.some((t) => t.state === "running");
/* one answer for every action with more than a name */
async function send(action, target, extra, label) {
    const r = await NM.ask(action, target, extra);
    NM.toast(r.ok ? label + ": started" : label + ": did not work", r.text);
    if (r.ok) setTimeout(async () => { const v = await NM.view1("tasks"); NM.setTasks(v); }, 400);
    return r.ok;
}

/* ---------- updates ---------- */
const boxUpdates = () => list(NM.v3() ? NM.readEvery("updates", null, 120).containers : []);
NM.hasUpdate = (name) => boxUpdates().some((u) => u.name === name && u.status === "update" && !u.ignored);
let hid = false;
NM.ui.showIgnored = () => { hid = !hid; NM.draw(); };
NM.updates3 = function () {
    const r = NM.readEvery("updates", null, 60);
    const can = NM.v32() ? list(r.apps).filter((a) => a.upgrade && !a.ignored && a.state !== "STOPPED").length + list(r.containers).filter((b) => b.status === "update" && !b.ignored && !/^ix-/.test(b.name)).length : 0;
    const all = can > 1 ? bt("dl", "Update all " + can, "pri", { act: "update.all", target: "all", label: "Update all " + can, dis: busy() }) : "";
    const head = (n) => `<div class="toolbar"><h1>Updates</h1>${n == null ? "" : `<span class="chip ${n ? "on" : ""}">${n} available</span>`}<span class="sp"></span><span class="lbl">${r.checked ? "Images checked " + ago(r.checked) : ""}</span>${all}${bt("restart", "Check now", "", { act: "update.check", target: "now", label: "Check for updates" })}</div>`;
    if (r.loading) return head() + `<div class="card">${loading()}</div>`;
    if (r.error) return head() + `<div class="card">${failed(r.error, { reload: "updates" })}</div>`;
    const apps = list(r.apps), box = list(r.containers), sys = r.system || {};
    const upA = apps.filter((a) => a.upgrade && !a.ignored), upB = box.filter((b) => b.status === "update" && !b.ignored), ign = apps.filter((a) => a.upgrade && a.ignored).length + box.filter((b) => b.status === "update" && b.ignored).length;
    const cols = 'style="--c:28px minmax(150px,1.1fr) minmax(170px,1fr) 250px"', off = busy();
    const btns = (act, name, key, ignored) => `<div class="acts">${bt("x", ignored ? "Show again" : "Ignore this version", "", { act: "update.ignore", target: key, label: ignored ? "Shown again" : "Ignored" })}${ignored ? "" : bt("dl", "Update", "pri", { act, target: name, label: "Update " + known(name).title, dis: off })}</div>`;
    const appRow = (a) => `<div class="gr" ${cols}>${sic(a.name)}<span title="${esc(a.name)}">${esc(known(a.name).title)}${a.state && a.state !== "RUNNING" ? ` <span class="tag ${a.state === "CRASHED" ? "fail" : "warn"}">${esc(a.state.toLowerCase())}</span>` : ""}</span><span class="mono">${esc(a.version || "not known")}${a.upgrade && a.latest ? " to " + esc(a.latest) : ""}</span>${a.upgrade ? btns("update.app", a.name, "app:" + a.name + ":" + (a.latest || ""), a.ignored) : NM.v32() && a.state === "STOPPED" ? `<div class="acts">${bt("play", "Start", "", { act: "app.start", target: a.name, label: "Start " + known(a.name).title, dis: off })}</div>` : '<span class="lbl r">Up to date</span>'}</div>`;
    const boxRow = (b) => `<div class="gr" ${cols}>${sic(b.name)}<span class="nm2"><b>${esc(known(b.name).title)}</b><span class="mono">${esc(b.name)}</span></span><span class="mono lbl" style="overflow:hidden;text-overflow:ellipsis" title="${esc(b.image)}">${esc(b.image)}</span>${/^ix-/.test(b.name) ? '<span class="lbl r">Comes with its TrueNAS app</span>' : btns("update.container", b.name, "container:" + b.name + ":" + (b.digest || ""), b.ignored)}</div>`;
    const n = (s) => box.filter((b) => b.status === s), unknown = n("unknown");
    const rows = box.filter((b) => b.status === "update" && (hid || !b.ignored));
    return `${head(upA.length + upB.length + (sys.available ? 1 : 0))}
${sys.none ? "" : `<div class="card"><div class="ch"><h2>TrueNAS system</h2><span class="sp"></span>${sys.available ? '<span class="tag info">Update available</span>' : sys.error ? '<span class="tag mute">Not checked: no answer from the update server</span>' : sys.status ? '<span class="tag ok">Up to date</span>' : ""}</div><div class="gr" style="--c:28px minmax(0,1fr) auto">${sic("truenas")}<span>TrueNAS</span><span class="mono r">${esc(sys.current || "not known")}${sys.available && sys.new ? " to " + esc(sys.new) : ""}</span></div>${sys.available ? '<p class="lbl" style="white-space:normal;margin-top:8px">This one restarts the server, so it is started on the TrueNAS page only: ${esc(String((NM.prefs || {}).agent || "").replace(/:\d+$/, ""))}/ui/system/update</p>' : ""}</div>
<div class="card"><div class="ch"><h2>TrueNAS apps</h2><span class="sub">${apps.length} installed, TrueNAS takes a snapshot before each update</span></div>${apps.slice().sort((x, y) => (y.upgrade && !y.ignored ? 1 : 0) - (x.upgrade && !x.ignored ? 1 : 0) || String(x.name).localeCompare(String(y.name))).map(appRow).join("") || empty("No TrueNAS apps reported")}</div>`}
<div class="card"><div class="ch"><h2>Containers</h2><span class="sub">If the new version does not run, the old one is put back</span></div>${r.note ? empty(r.note) : rows.map(boxRow).join("") || empty("Every image is up to date")}
<div class="lbl" style="white-space:normal;margin-top:10px">${n("current").length} up to date, ${n("local").length} built on your server, ${n("pinned").length} fixed to one version${unknown.length ? `, ${unknown.length} not checked: ${unknown.slice(0, 6).map((b) => esc(b.name) + " (" + esc(b.why || "no answer") + ")").join(", ")}` : ""}</div></div>
${ign ? `<div>${bt("eye", hid ? "Hide ignored updates" : ign + " ignored, show them", "", { ui: "showIgnored" })}</div>` : ""}`;
};

/* ---------- clean up ---------- */
let pick = null, open = {}, scanAt = 0;
const groups = () => list(NM.read("cleanup").groups);
const chosen = () => groups().flatMap((g) => list(g.items)).filter((i) => pick && pick.has(i.id));
const total = (a) => a.reduce((s, i) => s + (num(i.size) || 0), 0);
NM.ui.cleanOpen = (k) => { open[k] = !open[k]; NM.draw(); };
NM.ui.cleanAgain = () => { pick = null; NM.read("cleanup", "again", true); NM.forget("cleanup"); NM.draw(); };
document.addEventListener("change", (e) => {
    const t = e.target, d = t.dataset || {};
    if (d.item != null && pick) { if (t.checked) pick.add(d.item); else pick.delete(d.item); }
    else if (d.group && pick) list((groups().find((g) => g.key === d.group) || {}).items).forEach((i) => { if (t.checked) pick.add(i.id); else pick.delete(i.id); });
    else return;
    t.blur(); NM.draw();
});
NM.after.cleanup = (m) => { m.querySelectorAll("input[data-some]").forEach((i) => { i.checked = i.hasAttribute("checked"); i.indeterminate = i.dataset.some === "1"; }); m.querySelectorAll("input[data-item]").forEach((i) => { i.checked = i.hasAttribute("checked"); }); };
NM.cleanup3 = function () {
    const r = NM.read("cleanup"), g = list(r.groups);
    const head = (x) => `<div class="toolbar"><h1>Clean up</h1>${x || ""}<span class="sp"></span><span class="lbl">${r.at ? "Scanned " + ago(r.at) : ""}</span>${bt("restart", "Scan again", "", { ui: "cleanAgain" })}</div>`;
    if (r.loading) return head() + `<div class="card">${empty("Scanning the server. This can take a minute or two.")}</div>`;
    if (r.error) return head() + `<div class="card">${failed(r.error, { reload: "cleanup" })}</div>`;
    if (!pick || r.at !== scanAt) { scanAt = r.at; pick = new Set(g.filter((x) => x.on).flatMap((x) => list(x.items)).map((i) => i.id)); }
    const mine = chosen(), free = g.filter((x) => x.key !== "folders");
    const row = (x) => {
        const it = list(x.items), n = it.filter((i) => pick.has(i.id)).length, no = !it.length;
        return `<div class="cat ${no ? "off" : ""}"><input class="cb" type="checkbox" data-group="${esc(x.key)}" data-some="${n && n < it.length ? 1 : 0}" aria-label="Choose ${esc(x.title)}" ${n && n === it.length ? "checked" : ""} ${no ? "disabled" : ""}><button type="button" class="fold" data-ui="cleanOpen" data-arg="${esc(x.key)}" aria-expanded="${!!open[x.key]}" aria-label="Show ${esc(x.title)}" ${no ? "disabled" : ""}>${ico(open[x.key] ? "down" : "chev")}</button><div><b>${esc(x.title)}</b><small>${esc(x.about)}</small></div><span></span><span class="r num t-mute">${it.length} item${it.length === 1 ? "" : "s"}</span><span class="r num" style="font-weight:600">${no || !num(x.size) ? "" : fmtBytes(x.size)}</span></div>${open[x.key] ? it.map((i) => `<label class="cit"><input class="cb" type="checkbox" data-item="${esc(i.id)}" ${pick.has(i.id) ? "checked" : ""}><span class="mono" style="overflow:hidden;text-overflow:ellipsis" title="${esc(i.name)}">${esc(i.name)}</span><span></span><span class="r t-mute">${esc(i.note)}</span><span class="r num">${num(i.size) ? fmtBytes(i.size) : ""}</span></label>`).join("") : ""}`;
    };
    return `${head(`<span class="chip on">Can be freed <b class="num">${fmtBytes(total(free.flatMap((x) => list(x.items))))}</b></span>`)}
<div class="arow"><div class="card" style="padding:0">${g.map(row).join("")}<div class="safe">${ico("shield")}You see the full list before anything is cleaned. App folders are moved to backups, never deleted. Your manual snapshots are never listed.</div>
<div class="cbar"><b class="num">${mine.length} chosen, ${fmtBytes(total(mine))}</b><span class="sp"></span>${bt("file", "Preview and clean", "pri", { ui: "cleanPreview", dis: !mine.length || busy() })}</div></div>
<div class="side-s"><div class="card"><div class="ch"><h2>Every week</h2></div><div class="seg wide" role="group"><button type="button" class="${r.weekly ? "" : "on"}" data-ui="weekly" data-arg="off">Off</button><button type="button" class="${r.weekly ? "on" : ""}" data-ui="weekly" data-arg="on">Sunday 04:00</button></div><p class="lbl" style="white-space:normal;margin-top:10px">Only image layers without a name and the build cache. Volumes, folders and snapshots are never cleaned by themselves.</p></div>
<div class="card"><div class="ch"><h2>Kept on purpose</h2></div><p class="lbl" style="white-space:normal">Anything a container uses, running or stopped. Snapshots of the last 30 days. These folders: ${(Array.isArray(r.kept) ? r.kept : []).map((k) => esc(k)).join(", ")}.</p></div></div></div>`;
};
NM.ui.weekly = async (v) => { const r = await NM.ask("cleanup.weekly", v); NM.toast(r.ok ? "Weekly clean up: " + v : "Not changed", r.text); if (r.ok) { const c = NM.read("cleanup"); c.weekly = v === "on"; NM.draw(); } };
let ready = null;
NM.ui.cleanPreview = async () => {
    const ids = chosen().map((i) => i.id);
    let r;
    try { r = await NM.call("cleanup_preview", { items: ids }); } catch (e) { r = { ok: false, error: String(e) }; }
    if (!r || !r.ok) { NM.toast("No preview", (r && r.error) || "No answer"); return; }
    ready = r.preview_id;
    const hard = list(r.items).filter((i) => /^(volume|snaps)\|/.test(i.id)).length;
    layer().innerHTML = `<div class="scrim" data-ui="close"></div><div class="modal" role="dialog" aria-label="Preview"><div class="dh"><h2 style="flex:1">This will be cleaned</h2>${ib("x", "Close", "", { ui: "close" })}</div><div class="rmlist">${list(r.items).map((i) => `<div><span class="mono">${esc(i.name)}</span><span class="lbl">${/^folder\|/.test(i.id) ? "moved to backups" : esc(i.note)}</span><span class="num">${num(i.size) ? fmtBytes(i.size) : ""}</span></div>`).join("")}</div>
${hard ? `<div class="lbl t-warn" style="white-space:normal">${hard} item${hard === 1 ? " is a volume or" : "s are volumes or"} old snapshots. That cannot be undone.</div>` : ""}
<div class="mfoot"><b class="num">${list(r.items).length} items, ${fmtBytes(r.size)}</b><span class="sp"></span>${bt("x", "Cancel", "", { ui: "close" })}${bt("trash", "Clean now", "dng", { ui: "cleanGo" })}</div></div>`;
};
NM.ui.cleanGo = async (_, b) => { if (b) b.disabled = true; if (await send("cleanup.apply", "", { confirm: true, preview_id: ready }, "Clean up")) { pick = null; NM.ui.close(); } else if (b) b.disabled = false; };

/* ---------- remove a container ---------- */
let rm = null;
NM.ui.remove = (name) => { rm = { name, mode: "container", snap: true }; removeBox(); };
NM.ui.rmMode = (m) => { rm.mode = m; removeBox(); };
NM.ui.rmGo = async (_, b) => { if (b) b.disabled = true; if (await send("container.remove", rm.name, { confirm: true, mode: rm.mode, snapshot: rm.snap, confirm_name: rm.typed || "" }, "Remove " + rm.name)) NM.ui.close(); else if (b) b.disabled = false; };
document.addEventListener("change", (e) => { if (e.target.id === "rmSnap") rm.snap = e.target.checked; });
document.addEventListener("input", (e) => { if (e.target.id === "rmName") { rm.typed = e.target.value; const b = document.getElementById("rmGo"); if (b) b.disabled = rm.typed !== rm.name || busy(); } });
function removeBox() {
    const r = NM.read("remove", rm.name), title = known(rm.name).title;
    const top = `<div class="scrim" data-ui="close"></div><div class="modal rm3" role="dialog" aria-label="Remove ${esc(title)}" data-name="${esc(rm.name)}"><div class="dh">${sic(rm.name)}<div style="flex:1;min-width:0"><h2>Remove ${esc(title)}</h2><span class="mono lbl">${esc(rm.name)}</span></div>${ib("x", "Close", "", { ui: "close" })}</div>`;
    if (r.loading) { layer().innerHTML = top + loading() + "</div>"; setTimeout(() => { if (layer().querySelector(".rm3")) removeBox(); }, 400); return; }
    if (!r.ok) { layer().innerHTML = top + `<p style="white-space:normal">${esc(r.error || "No answer")}</p><div class="mfoot"><span class="sp"></span>${bt("x", "Close", "", { ui: "close" })}</div></div>`; return; }
    const vols = list(r.volumes), f = r.folder, shared = vols.find((v) => v.used_by), fshared = f && f.used_by;
    const opt = (m, t, d, no) => `<button type="button" class="opt ${rm.mode === m ? "on" : ""}" aria-pressed="${rm.mode === m}" data-ui="rmMode" data-arg="${m}" ${no ? "disabled" : ""}><span class="rd"></span><div><b>${t}</b><small>${no || d}</small></div></button>`;
    const gone = [["Container " + rm.name, null]].concat(rm.mode === "container" ? [] : vols.map((v) => ["Volume " + v.name, v.size]), rm.mode === "all" && f ? [["Folder " + f.path + ", moved to backups", f.size]] : []);
    layer().innerHTML = `${top}<div class="opts">
${opt("container", "Container only, keep its data", "Volumes and the app folder stay.")}
${vols.length ? opt("volumes", "Container and its volumes", "Deletes " + vols.length + " volume" + (vols.length === 1 ? "" : "s") + ". The app folder stays.", shared && "Not possible: " + esc(shared.name) + " is also used by " + esc(shared.used_by)) : ""}
${f ? opt("all", "Container, volumes and app folder", "The folder " + esc(f.path) + " is moved to backups, not deleted.", (shared && "Not possible: a volume is also used by " + esc(shared.used_by)) || (fshared && "Not possible: the folder is also used by " + esc(fshared))) : ""}</div>
<div class="rmlist">${gone.map((x) => `<div><span>${esc(x[0])}</span><span class="num">${num(x[1]) == null ? "" : fmtBytes(x[1])}</span></div>`).join("")}</div>
${rm.mode === "container" ? "" : `<label class="lab"><input class="cb" id="rmSnap" type="checkbox" ${rm.snap ? "checked" : ""}>Take a snapshot first, so the data can be brought back</label>`}
${r.project ? `<div class="lbl" style="white-space:normal">It comes back if you start the project ${esc(r.project)} again.</div>` : ""}
<label class="fl" style="display:block">Type <b class="mono">${esc(rm.name)}</b> to confirm<input id="rmName" class="inp" type="text" autocomplete="off" spellcheck="false" value="${esc(rm.typed || "")}"></label>
<div class="mfoot"><span class="sp"></span>${bt("x", "Cancel", "", { ui: "close" })}<button type="button" class="btn dng" id="rmGo" data-ui="rmGo" ${rm.typed === rm.name && !busy() ? "" : "disabled"}>${ico("trash")}Remove</button></div></div>`;
    if (rm.focus !== rm.mode) rm.focus = rm.mode;
}

/* ---------- disks and pools ---------- */
NM.poolTrend = (p) => {
    const t = p.trend || {};
    if (!NM.v3()) return "";
    const d = num(t.per_day), m = num(t.full_in_months);
    return `<span>Growth</span><span class="num">${d == null ? "known after 3 days of readings" : (d < 0 ? "less by " : "") + fmtBytes(Math.abs(d)) + " a day"}</span>${m == null ? "" : `<span>Full in</span><span class="num">${m > 60 ? "more than 5 years" : "about " + (m < 2 ? m + " months" : Math.round(m) + " months")}</span>`}`;
};
NM.diskMore = (d) => {
    if (!NM.v3()) return "";
    const left = num(d.test_left), t = list(d.tests)[0], bad = list(d.counters).filter((c) => /^(Pending|Media|Cable|Spin)/.test(c.name));
    return `<div class="kv" style="margin-top:8px">${bad.map((c) => `<span>${esc(c.name)}</span><span class="num ${/^(Pending|Media)/.test(c.name) && num(c.value) ? "t-fail" : ""}">${num(c.value) == null ? "not known" : num(c.value)}${c.name === "Cable errors" && num(c.value) ? " in its whole life" : ""}</span>`).join("")}<span>Last self test</span><span class="${t && !t.ok ? "t-fail" : ""}">${t ? esc(t.type || "Test") + ", " + (t.ok ? "passed" : esc(t.status)) + (num(t.hours) == null ? "" : ", at " + num(t.hours) + " h") : "none on record"}</span></div>
<div style="display:flex;gap:8px;align-items:center;margin-top:12px">${left != null && left > 0 ? `<span class="lbl">Test running, ${left} % left</span>` : bt("play", "Short test", "", { act: "disk.short", target: d.name, label: "Short test of " + d.name }) + bt("play", "Long test", "", { act: "disk.long", target: d.name, label: "Long test of " + d.name })}</div>`;
};
/* acknowledge and snooze of an issue */
NM.quiet = (i) => (i.id ? NM.handleRow(i) : "");
NM.boxMore = (c) => (!NM.v3() ? "" : (NM.hasUpdate(c.name) && !/^ix-/.test(c.name) ? bt("dl", "Update", "pri", { act: "update.container", target: c.name, label: "Update " + known(c.name).title, dis: busy() }) : "") + bt("trash", "Remove", "", { ui: "remove", arg: c.name }));
NM.day3 = day;
})();
