"use strict";
(function () {
const { esc, num, list, fmtBytes, bt, ico, empty, failed, needsAgent } = window.NM.kit;
let all = false;
window.NM.ui.allSets = () => { all = !all; window.NM.draw(); };
window.NM.page("storage", function () {
    const NM = window.NM, st = NM.data().storage || {}, last = (x) => (/^boot-pool/.test(String(x.name)) ? 1 : 0), pools = list(st.pools).slice().sort((a, b) => last(a) - last(b)), sets = list(st.datasets).slice().sort((a, b) => last(a) - last(b)), disks = list(st.disks);
    const day = (s) => (num(s) == null ? "not known" : new Date(num(s) * 1000).toLocaleDateString("en-GB"));
    const or = (v, unit) => (num(v) == null ? "not known" : num(v) + unit);
    const top = `<div class="toolbar"><h1>Storage</h1><span class="chip">Pools <em class="num">${pools.length}</em></span><span class="chip">Disks <em class="num">${disks.length}</em></span></div>`;
    if (!NM.connected()) return top + `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;

    const poolCards = pools.map((p) => {
        const scan = p.scan || {}, cap = num(p.cap), errors = num(scan.errors);
        const last = scan.running ? "running" + (num(scan.percent) == null ? "" : ", " + Math.round(num(scan.percent)) + " percent") : num(scan.finished) == null ? "none on record" : day(scan.finished);
        return `<div class="card"><div class="ch"><h2>${esc(p.name)}</h2><span class="${p.health === "ONLINE" ? "tag ok" : "tag fail"}">${p.health === "ONLINE" ? "Online" : esc(p.health || "not known")}</span><span class="sp"></span>${p.plain ? "" : bt("scan", "Scrub", "", { act: "pool.scrub", target: p.name, label: "Scrub of " + p.name })}</div>
<div class="big num">${fmtBytes(p.alloc)}<span class="unit">of ${fmtBytes(p.size)}</span><span class="unit" style="margin-left:10px">${cap == null ? "" : cap + " %"}</span></div>
<div class="meter ${cap >= 80 ? "warn" : ""}" style="margin:10px 0 12px"><b style="width:${cap == null ? 0 : Math.min(100, cap)}%"></b></div>
<div class="kv"><span>Free</span><span class="num">${fmtBytes(p.free)}</span>${p.plain ? "" : `<span>Last scrub</span><span class="num">${last}</span><span>Scrub result</span><span class="num">${errors == null ? "not known" : errors + " errors"}${scan.took ? ", took " + esc(scan.took) : ""}</span>`}${NM.poolTrend(p)}</div></div>`;
    }).join("") || empty("No pools reported");

    const diskCards = disks.map((d) => {
        const tag = d.smart === "passed" ? "tag ok" : d.smart === "failed" ? "tag fail" : "tag mute";
        const body = d.smart === "standby" ? '<div class="lbl">In standby, no reading without waking it</div>'
            : `<div class="kv"><span>Temperature</span><span class="num">${or(d.temp, " C")}</span><span>Power on</span><span class="num">${or(d.power_on_hours, " h")}${num(d.power_on_hours) == null ? "" : ", " + (num(d.power_on_hours) / 8766).toFixed(1) + " years"}</span>${num(d.reallocated) == null && NM.v3() ? "" : `<span>Reallocated sectors</span><span class="num">${or(d.reallocated, "")}</span>`}${num(d.wear_percent) == null && NM.v3() ? "" : `<span>Wear</span><span class="num">${or(d.wear_percent, " %")}</span>`}</div>`;
        return `<div class="card"><div class="dk-top"><div class="dk-ic">${ico("disk")}</div><div style="flex:1;min-width:0"><h3 class="mono" style="font-size:15px">${esc(d.name)}</h3><span class="lbl">${esc(d.model || "Unknown model")}, ${fmtBytes(d.size)} ${esc(d.kind)}, ${d.pool ? "in " + esc(d.pool) : "not in a pool"}</span></div><span class="${tag}">Health: ${esc(d.smart || "not known")}</span></div>${body}${d.smart === "standby" ? "" : NM.diskMore(d)}</div>`;
    }).join("") || empty("No disks reported");

    const cols = 'style="--c:minmax(0,1fr) 110px 100px 130px 120px"', total = num(st.snapshot_total);
    /* TrueNAS keeps its own data in these: nothing to do there */
    const inner = (d) => /^boot-pool|\/\.system|\/ix-apps/.test(String(d.name)), hidden = sets.filter(inner).length;
    const rows = sets.filter((d) => all || !inner(d)).map((d) => {
        const s = d.snapshots || {};
        return `<div class="gr" ${cols}><button type="button" class="nmb" title="Show its snapshots" data-ui="snaps" data-arg="${esc(d.name)}">${esc(d.name)}</button><span class="r num">${fmtBytes(d.used)}</span><span class="r num">${or(s.count, "")}</span><span class="num">${num(s.newest) == null ? "none" : day(s.newest)}</span><div class="acts">${bt("snap", "Snapshot", "", { act: "dataset.snapshot", target: d.name, label: "Snapshot of " + d.name })}</div></div>`;
    }).join("");
    return `${top}<div class="cols2">${poolCards}</div><div class="cols2">${diskCards}</div>
<div class="card"><div class="ch"><h2>Datasets</h2>${total == null ? "" : `<span class="sub">${total} snapshots in total</span>`}</div>${rows ? `<div class="gr h" ${cols}><span>Name</span><span class="r">Used</span><span class="r">Snapshots</span><span>Newest</span><span></span></div>${rows}` : empty("No datasets reported")}${hidden ? `<div style="margin-top:10px">${bt("eye", all ? "Hide system datasets" : hidden + " system datasets, show them", "", { ui: "allSets" })}</div>` : ""}</div>
${NM.v3() ? "" : needsAgent("Capacity trend") + needsAgent("SMART tests")}`;
});
})();
