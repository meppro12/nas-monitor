"use strict";
(function () {
const { esc, num, list, fmtBytes, ico, ib, sic, empty, failed, needsAgent, known, done } = window.NM.kit;
const SIZE = 15, s = { chip: "all", q: "", key: "state", dir: 1, page: 1 };
const cols = 'style="--c:28px minmax(150px,1.2fr) 100px 70px 80px 90px minmax(150px,1fr) minmax(130px,.8fr) 126px"';
const cut = 'style="overflow:hidden;text-overflow:ellipsis"';
const run = (c) => c.state === "running";
const over = (c) => !run(c) && (done(c, list(window.NM.data().containers)) || window.NM.restful(c));
const TEST = { all: () => true, running: run, stopped: (c) => !run(c) && !over(c), finished: over, unhealthy: (c) => run(c) && c.health === "unhealthy" };
const rank = (c) => (over(c) ? 3 : !run(c) ? 0 : c.health === "unhealthy" ? 1 : 2);
const VALUE = { state: rank, cpu: (c) => (num(c.cpu) == null ? -1 : num(c.cpu)), mem: (c) => (num(c.mem) == null ? -1 : num(c.mem)) };
const byName = (a, b) => String(a.name || "").localeCompare(String(b.name || ""));

function row(c) {
    const up = run(c), name = esc(c.name), cpu = num(c.cpu);
    const cls = over(c) ? "t-mute" : !up ? "t-fail" : c.health === "unhealthy" ? "t-warn" : "t-ok";
    const acts = window.NM.openIcon(c) + ib("file", "Show log", "", { act: "log.tail", target: c.name }) + (up
        ? ib("restart", "Restart", "", { act: "container.restart", target: c.name, label: "Restart " + c.name }) + ib("stop", "Stop", "", { act: "container.stop", target: c.name, label: "Stop " + c.name })
        : ib("play", "Start", "", { act: "container.start", target: c.name, label: "Start " + c.name }));
    return `<div class="gr go" data-ui="detail" data-arg="${name}" data-peek="box:${name}" ${cols}>${sic(c.name)}<button type="button" class="nm2" data-ui="detail" data-arg="${name}"><b>${esc(known(c.name).title)}</b><span class="mono">${name}</span></button><span class="${cls}">${window.NM.working(c.name) ? `<span class="spin2 sm"></span>${window.NM.working(c.name)}` : over(c) ? (window.NM.restful(c) ? "off, fine" : "finished") : esc((up && c.health) || c.state || "not known")}</span><span class="r num" title="Running in the last 24 hours">${window.NM.upPct(c.name) || "none"}</span><span class="r num">${!up ? "none" : cpu == null ? "not known" : cpu.toFixed(1) + " %"}</span><span class="r num">${up ? fmtBytes(c.mem) : "none"}</span><span class="mono lbl" ${cut} title="${esc(c.image)}">${window.NM.hasUpdate(c.name) ? '<span class="tag info">Update</span> ' : ""}${esc(c.image)}</span><span class="lbl" ${cut}>${esc(c.status)}</span><div class="acts">${acts}</div></div>`;
}
const head = (key, label, cls) => `<button type="button" class="${cls || ""} ${s.key === key ? "on" : ""}" data-ui="sortBoxes" data-arg="${key}">${label}${s.key === key ? ico(s.dir > 0 ? "up" : "down") : ""}</button>`;
function body() {
    const all = list(window.NM.data().containers), q = s.q.trim().toLowerCase();
    const hit = all.filter(TEST[s.chip]).filter((c) => !q || String(c.name).toLowerCase().includes(q) || String(c.image).toLowerCase().includes(q) || known(c.name).title.toLowerCase().includes(q));
    hit.sort((a, b) => (s.key === "name" ? s.dir * byName(a, b) : s.dir * (VALUE[s.key](a) - VALUE[s.key](b)) || byName(a, b)));
    const pages = Math.max(1, Math.ceil(hit.length / SIZE)), page = Math.min(s.page, pages), from = (page - 1) * SIZE, part = hit.slice(from, from + SIZE);
    const pager = pages > 1 ? `<div class="pager">${Array.from({ length: pages }, (_, i) => `<button type="button" class="${i + 1 === page ? "on" : ""}" data-ui="boxPage" data-arg="${i + 1}">${i + 1}</button>`).join("")}</div>` : "";
    return `<div class="gr h" ${cols}><span></span>${head("name", "Name")}${head("state", "State")}<span class="r">24 hours</span>${head("cpu", "CPU", "r")}${head("mem", "Memory", "r")}<span>Image</span><span>Status</span><span></span></div>${part.map(row).join("") || `<div style="padding:14px 0">${empty("No container matches")}</div>`}<div class="pgr"><span class="lbl num">${hit.length ? `Showing ${from + 1} to ${from + part.length} of ${hit.length}` : ""}</span>${pager}</div>`;
}
const redraw = () => { const el = document.getElementById("cBody"); if (el) el.innerHTML = body(); };
window.NM.ui.boxChip = (c) => { s.chip = c; s.page = 1; window.NM.draw(); };
window.NM.ui.boxPage = (p) => { s.page = Number(p); redraw(); };
window.NM.ui.sortBoxes = (k) => { if (s.key === k) s.dir = -s.dir; else { s.key = k; s.dir = k === "cpu" || k === "mem" ? -1 : 1; } s.page = 1; redraw(); };
document.addEventListener("input", (e) => { if (e.target.id === "cFilter") { s.q = e.target.value; s.page = 1; redraw(); } });

window.NM.page("containers", function () {
    const NM = window.NM, all = list(NM.data().containers);
    const chip = (id, label) => `<button type="button" class="chip ${s.chip === id ? "on" : ""}" aria-pressed="${s.chip === id}" data-ui="boxChip" data-arg="${id}">${label}<em class="num">${all.filter(TEST[id]).length}</em></button>`;
    const top = `<div class="toolbar"><h1>Containers</h1><div class="chips">${chip("all", "All")}${chip("running", "Running")}${chip("stopped", "Stopped")}${chip("unhealthy", "Unhealthy")}${chip("finished", "Finished")}</div><span class="sp"></span><label class="search">${ico("search")}<input id="cFilter" type="text" placeholder="Filter by name" value="${esc(s.q)}" autocomplete="off" aria-label="Filter by name"></label></div>`;
    if (!all.length) return top + `<div class="card">${NM.connected() ? empty("No containers reported") : failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>` + (NM.v3() ? "" : needsAgent("Image updates and remove"));
    return `${top}<div class="card" id="cBody">${body()}</div>${NM.v3() ? "" : needsAgent("Image updates and remove")}`;
});
})();
