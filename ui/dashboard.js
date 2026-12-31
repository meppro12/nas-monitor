"use strict";
(function () {
const { esc, num, list, fmtBytes, fmtRate, spark, chart, evRow, bt, ib, sic, empty, failed, known, done, events: lines } = window.NM.kit;
function dashboard() {
    const NM = window.NM, d = NM.data(), l = NM.live(), h = list(NM.points()), st = d.storage || {}, pools = list(st.pools), pool = pools.find((p) => p.name !== "boot-pool"), boot = pools.find((p) => p.name === "boot-pool");
    const L = NM.layout(), fit = (id, over, row) => Math.max(1, Math.floor((L.px(id) - over) / row));
    const mem = l.mem || {}, net = l.net || {}, gpu = l.gpu;
    if (!NM.connected()) return `<div class="now">${NM.mimic().head}</div>${NM.mimic().line}<div class="card"><div class="ch"><h2>The server does not answer</h2></div>${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;

    function graph(key, cls) {
        const vals = h.map((r) => num(r[key])).filter((v) => v != null);
        return vals.length < 2 ? "" : spark(vals, 176, 28, cls).replace("<svg ", `<svg data-ch="${NM.kit.keep({ w: 176, h: 28, L: 0, R: 0, T: 2, B: 2, fill: true, min: Math.min(...vals), max: Math.max(...vals), t: h.filter((r) => num(r[key]) != null).map((r) => num(r.t)), fmt: (v) => Math.round(num(v) * 10) / 10 + (key === "temp" ? " C" : " %"), series: [{ v: vals, cls }] })}" `);
    }
    function tile(name, note, value, unit, key, cls) {
        const s = graph(key, cls);
        const v = value == null ? '<span class="unit">not known</span>' : value;
        const u = value == null ? "" : `<span class="unit">${unit}</span>`;
        return `<div class="tile go" data-ui="metric" data-arg="${key}" data-peek="metric:${key}" role="button" tabindex="0"><div class="top"><span class="lbl">${name}</span><span class="lbl num">${note}</span></div><div class="big num">${v}${u}</div><div class="spark">${s}</div></div>`;
    }
    const whole = (v) => (num(v) == null ? null : Math.round(num(v)));

    const dj = NM.doctorJob();
    let qa = dj ? bt("doctor", "Run Doctor", "", { act: "job.run", target: dj, label: "Doctor" }) : "";
    if (pool && !pool.plain) qa += bt("scan", "Scrub pool", "", { act: "pool.scrub", target: pool.name, label: "Scrub of " + pool.name });
    qa += bt("dl", "Updates", "", { page: "updates" }) + bt("file", "Report", "", { ui: "report" });

    const load = num((l.load || [])[0]);
    const cpuNote = load == null ? "load not known" : "load " + load.toFixed(2);
    const temp = whole(l.temp);
    const tempNote = temp == null ? "" : temp < 80 ? "Normal" : '<span class="t-fail">Hot</span>';
    const gpuNote = gpu ? fmtBytes(gpu.mem_used) + " of " + fmtBytes(gpu.mem_total) : "";

    let pHealth = "not known", pHcls = "tag mute";
    if (pool && pool.health === "ONLINE") { pHealth = "Healthy"; pHcls = "tag ok"; }
    else if (pool && pool.health) { pHealth = esc(pool.health); pHcls = "tag fail"; }

    const topDatasets = list(st.datasets).filter((x) => pool && String(x.name).startsWith(pool.name + "/") && !String(x.name).slice(pool.name.length + 1).includes("/")).sort((a, b) => (num(b.used) || 0) - (num(a.used) || 0)).slice(0, 5);
    const short = (n) => esc(String(n || "").replace(pool.name + "/", ""));
    const poolBody = !pool ? empty("No pool reported") : `<div class="big num">${fmtBytes(pool.alloc)}<span class="unit">of ${fmtBytes(pool.size)}</span><span class="unit" style="margin-left:10px">${num(pool.cap) == null ? "" : num(pool.cap) + " %"}</span></div><div class="stack" style="margin:10px 0 2px">${topDatasets.map((ds, i) => `<b data-peek="data:${esc(ds.name)}" data-ui="snaps" data-arg="${esc(ds.name)}" style="flex:${num(ds.used) || 0};background:var(--d${i + 1})"></b>`).join("")}</div><div class="dsl">${topDatasets.map((ds, i) => `<span class="sw" style="background:var(--d${i + 1})"></span><button type="button" class="nmb" data-peek="data:${esc(ds.name)}" data-ui="snaps" data-arg="${esc(ds.name)}">${short(ds.name)}</button><span class="v num">${fmtBytes(ds.used)}</span>`).join("")}</div><div class="lbl num" style="margin-top:auto;display:flex;justify-content:space-between"><span>Free ${fmtBytes(pool.free)}</span>${boot ? `<span>Boot-pool ${fmtBytes(boot.alloc)} of ${fmtBytes(boot.size)}</span>` : ""}</div>`;

    let netChart = empty("No history yet");
    if (h.length >= 2) {
        const rx = h.map((r) => num(r.rx) || 0), tx = h.map((r) => num(r.tx) || 0), max = Math.max(1, ...rx, ...tx) * 1.1;
        netChart = chart({ w: [160, 324, 512, 700, 880, 1060][L.w("network") - 1], h: Math.max(110, L.px("network") - 100), L: 62, min: 0, max, ticks: [0, max / 2, max], fmt: (v) => fmtBytes(v), tip: (v) => fmtRate(v), t: h.map((r) => num(r.t)), xl: NM.axis(h, 3), series: [{ v: rx, cls: "info", n: "Download" }, { v: tx, cls: "d3", area: false, n: "Upload" }] });
    }

    const up = NM.v3() && !!d.uptime;
    const every = list(d.containers), rank = (c) => (c.state === "running" ? (c.health === "unhealthy" ? 1 : 2) : done(c, every) ? 3 : NM.restful(c) ? 4 : 0);
    const boxes = every.slice().sort((a, b) => {
        if (rank(a) !== rank(b)) return rank(a) - rank(b);
        return String(a.name || "").localeCompare(String(b.name || ""));
    });
    const running = boxes.filter((c) => c.state === "running").length, stopped = boxes.filter((c) => rank(c) === 0).length;
    const room = fit("services", 78, L.svc), few = boxes.length > room ? Math.max(1, room - 1) : boxes.length;
    const rows = boxes.slice(0, few).map((c) => {
        const cls = rank(c) > 2 ? "t-mute" : c.state !== "running" ? "t-fail" : c.health === "unhealthy" ? "t-warn" : "t-ok";
        const acts = ib("file", "Show log", "", { act: "log.tail", target: c.name }) + (c.state === "running"
            ? ib("restart", "Restart", "", { act: "container.restart", target: c.name, label: "Restart " + c.name })
            : ib("play", "Start", "", { act: "container.start", target: c.name, label: "Start " + c.name }));
        return `<div class="svc go" data-ui="detail" data-arg="${esc(c.name)}" data-peek="box:${esc(c.name)}" role="button" tabindex="0"><div class="nm">${sic(c.name)}<div><b>${esc(known(c.name).title)}</b><span class="mono">${esc(c.name)}</span></div></div>${up ? `${NM.bars(c.name) || "<span></span>"}<span class="lbl num">${NM.upPct(c.name)}</span>` : `<span class="mono lbl" style="overflow:hidden;text-overflow:ellipsis">${esc(c.image)}</span><span></span>`}<div class="st"><span class="${cls}">${NM.working(c.name) ? `<span class="spin2 sm"></span>${NM.working(c.name)}` : rank(c) === 4 ? "off, fine" : rank(c) === 3 ? "finished" : esc((c.state === "running" && c.health) || c.state || "not known")}</span></div><div class="acts">${acts}</div></div>`;
    }).join("");
    const services = boxes.length ? `<div class="svc-h"><span>Service, problems first</span><span>${up ? "Last 24 hours" : "Image"}</span><span></span><span style="text-align:right">State</span><span></span></div>${rows}${boxes.length > few ? `<button type="button" class="more" data-page="containers">Show ${boxes.length - few} more</button>` : ""}` : empty("No containers reported");

    const recent = NM.fold(lines(list(d.activity))).slice(0, fit("activity", 40, 50));
    const events = recent.map((e) => evRow({ st: e.ok === true ? "ok" : e.ok === false ? "warn" : "info", i: e.ok === true ? "check" : e.ok === false ? "alert" : "info", tx: esc(e.text), src: esc(e.source), rel: esc(String(e.time || "").slice(5)) }, false).replace("<div class=\"ev\"", `<div class="ev" data-peek="event" data-full="${esc(e.text)}" data-src="${esc(e.source)}" data-when="${esc(e.time)}" data-more="${esc(e.more || "")}"`)).join("") || empty("No activity yet");

    /* the other cards a person can add */
    const open = NM.openIssues(), sets = list(st.datasets), when = (t) => (num(t) ? new Date(num(t) * 1000).toLocaleDateString("en-GB") : "none");
    const line = (l1, r1, l2, go) => `<div class="mini${go ? " go" : ""}"${go ? ` ${go} role="button" tabindex="0"` : ""}><span class="ml"><b>${l1}</b>${l2 ? `<small>${l2}</small>` : ""}</span><span class="num">${r1}</span></div>`;
    const card = {
        system: () => ["System status", "", NM.rangeSeg(), `<div class="tiles">${tile("CPU", cpuNote, whole(l.cpu), "%", "cpu", "info")}${tile("RAM", "of " + fmtBytes(mem.total), num(mem.used) == null ? null : fmtBytes(mem.used), "", "mem", "acc")}${tile("Temperature", tempNote, temp, "C", "temp", "ok")}${tile("GPU", gpuNote, gpu ? whole(gpu.util) : null, "%", "gpu", "d3")}</div>`],
        storage: () => ["Storage pool", pool ? esc(pool.name) : "", `<span class="${pHcls}">${pHealth}</span>`, poolBody],
        network: () => ["Network", "", NM.rangeSeg(), `<div style="display:flex;gap:28px;margin-bottom:4px"><div class="go" data-ui="metric" data-arg="rx" data-peek="metric:rx" role="button" tabindex="0"><div class="big num" style="font-size:22px">${fmtRate(net.rx)}</div><div class="lbl">Download</div></div><div class="go" data-ui="metric" data-arg="tx" data-peek="metric:tx" role="button" tabindex="0"><div class="big num" style="font-size:22px">${fmtRate(net.tx)}</div><div class="lbl" style="color:var(--d3)">Upload</div></div></div>${netChart}`],
        services: () => ["Services", `${running} running${stopped ? ", " + stopped + " stopped" : ""}`, `<a class="lbl" href="#" data-page="containers">All containers</a>`, services],
        activity: () => ["Activity", "", `<a class="lbl" href="#" data-page="log">All events</a>`, events],
        issues: () => ["Open issues", String(open.length), `<a class="lbl" href="#" data-page="issues">All issues</a>`, open.slice(0, fit("issues", 44, 48)).map((i) => line(esc(i.title), `<span class="tag ${i.level === "fail" ? "fail" : "warn"}">${i.level === "fail" ? "Fault" : "Warning"}</span>`, esc(i.cause), `data-page="issues" data-peek="issue:${esc(i.id)}" data-issue="${esc(i.id)}"`)).join("") || empty("No open issues")],
        disks: () => ["Disks", "", `<a class="lbl" href="#" data-page="storage">Storage</a>`, list(st.disks).slice(0, fit("disks", 44, 48)).map((x) => line(esc(x.name) + " " + (num(x.temp) == null ? "" : num(x.temp) + " C"), `<span class="tag ${/pass/i.test(x.smart || "") ? "ok" : /standby|sleep/i.test(x.smart || "") ? "mute" : x.smart ? "fail" : "mute"}">${esc(x.smart || "not known")}</span>`, esc(x.model) + ", " + fmtBytes(x.size), `data-page="storage" data-peek="disk:${esc(x.name)}"`)).join("") || empty("No disks reported")],
        updates: () => {
            const r = NM.read("apps"), up = list(r && r.truenas).filter((x) => x.upgrade);
            return ["Updates", "", `<a class="lbl" href="#" data-page="updates">All updates</a>`, r.loading ? empty("Reading") : r.error ? empty(r.error) : `<div class="big num">${up.length}<span class="unit">available</span></div><div class="lbl" style="white-space:normal;margin-top:8px">${up.map((x) => esc(known(x.name).title)).join(", ") || "Everything is up to date"}</div>`];
        },
        snapshots: () => ["Snapshots", "", `<a class="lbl" href="#" data-page="storage">Datasets</a>`, `<div class="big num">${num(st.snapshot_total) == null ? "not known" : num(st.snapshot_total)}</div>` + sets.filter((x) => num((x.snapshots || {}).count)).sort((p, q) => q.snapshots.count - p.snapshots.count).slice(0, fit("snapshots", 80, 28)).map((x) => line(esc(x.name), num(x.snapshots.count) + ", " + when(x.snapshots.newest), "", `data-ui="snaps" data-arg="${esc(x.name)}" data-peek="data:${esc(x.name)}"`)).join("")],
        backups: () => ["Backups", "", `<a class="lbl" href="#" data-page="backups">All backups</a>`, NM.backupCard()],
        internet: () => ["Internet", "", `<a class="lbl" href="#" data-page="network">Network</a>`, NM.internetCard()],
        top: () => ["Busiest containers", "by memory", "", every.filter((c) => num(c.mem)).sort((p, q) => q.mem - p.mem).slice(0, fit("top", 44, 34)).map((c, i, a) => `<div class="mini go tp" data-ui="detail" data-arg="${esc(c.name)}" data-peek="box:${esc(c.name)}" role="button" tabindex="0">${sic(c.name)}<span class="tn">${esc(known(c.name).title)}</span><span class="meter"><b style="width:${(100 * c.mem / a[0].mem).toFixed(1)}%"></b></span><span class="num">${fmtBytes(c.mem)}</span><span class="num lbl">${num(c.cpu) == null ? "none" : num(c.cpu).toFixed(1) + " %"}</span></div>`).join("") || empty("No containers reported")],
    };
    Object.assign(card, NM.widgets({ d, l, mem, gpu, L, fit, every, boxes, rank, whole, graph, temp, cpuNote, tempNote, gpuNote, bytes: fmtBytes }));
    const mimic = NM.mimic();
    const cards = L.order.map((id, i) => {
        const [title, sub, right, body] = card[id]();
        return `<div class="card dc-${id} w${Math.ceil(L.w(id) / 2)} h${Math.ceil(L.h(id) / 3)} c${L.w(id)} r${L.h(id)}${NM.dragging === id ? " moving" : ""}" data-card="${id}"><div class="ch">${NM.gallery.icon(id)}<h2>${title}</h2><span class="sub num">${sub}</span><span class="sp"></span>${right}</div>${body}${NM.editing ? NM.editing.tools(id, title, i) : ""}</div>`;
    }).join("");
    return `${NM.editing ? NM.editing.bar() : `<div class="now">${mimic.head}${NM.workTag()}<div class="qa">${qa}${NM.kit.ib("grid", "Edit layout", "", { ui: "editLayout" })}</div></div>${mimic.line}`}
<div class="board${NM.editing ? " editing" : ""}">${cards || empty("Every card is hidden. Open Edit layout to add one.")}</div>`;
}
window.NM.page("dashboard", dashboard);
})();
