"use strict";
(function () {
const { esc, num, list, fmtBytes, bt, loading, empty, failed, needsAgent, inUse } = window.NM.kit;
window.NM.page("cleanup", function () {
    if (window.NM.v3 && window.NM.v3()) return window.NM.cleanup3();
    const NM = window.NM, r = NM.read("lostspace");
    if (r.loading || r.error) return `<div class="toolbar"><h1>Clean up</h1></div><div class="card">${r.loading ? loading() : failed(r.error, { reload: "lostspace" })}</div>`;
    const df = list(r.df), boxes = list(NM.data().containers), used = list(r.folders).filter((f) => inUse(f.path, boxes)), folders = list(r.folders).filter((f) => !inUse(f.path, boxes)), images = list(r.dangling_images), volumes = Array.isArray(r.volumes) ? r.volumes : [];
    const total = df.reduce((s, d) => s + (num(d.reclaimable) || 0), 0);
    const cols = 'style="--c:minmax(0,1fr) 80px 110px 130px"', two = 'style="--c:minmax(0,1fr) 110px"';
    const rows = df.map((d) => `<div class="gr" ${cols}><span>${esc(d.type)}</span><span class="r num">${num(d.count) == null ? "not known" : num(d.count)}</span><span class="r num">${fmtBytes(d.size)}</span><span class="r num">${fmtBytes(d.reclaimable)}</span></div>`).join("");
    const left = (images.length ? `<div class="gr" ${two}><span>${images.length} ${images.length === 1 ? "image" : "images"} without a name, shared parts counted more than once</span><span class="r num">${fmtBytes(images.reduce((s, i) => s + (num(i.size) || 0), 0))}</span></div>` : "")
        + folders.map((f) => `<div class="gr" ${two}><span class="mono">${esc(f.path)}</span><span class="r num">${fmtBytes(f.size)}</span></div>`).join("")
        + volumes.map((v) => `<div class="gr" ${two}><span class="mono">${esc(v)}</span><span class="r lbl">volume</span></div>`).join("");
    /* never show a command that moves or removes the folder of an app that exists */
    const cmds = list(r.commands).filter((c) => !used.some((f) => String(c.cmd).includes(f.path))).map((c) => `<div class="cmdl"><span class="lbl">${esc(c.label)}</span><code>${esc(c.cmd)}</code></div>`).join("");
    let donut = empty("Nothing to free");
    if (total > 0) {
        let offset = 25, circles = "", legend = "";
        df.filter((d) => num(d.reclaimable) > 0).forEach((d, i) => {
            const p = num(d.reclaimable) / total * 100, c = `var(--d${i % 5 + 1})`;
            circles += `<circle cx="21" cy="21" r="15.915" fill="none" stroke="${c}" stroke-width="5" stroke-dasharray="${p.toFixed(2)} ${(100 - p).toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}"/>`;
            legend += `<span class="sw" style="background:${c}"></span><span>${esc(d.type)}</span><span class="v num">${fmtBytes(d.reclaimable)}</span>`;
            offset -= p;
        });
        donut = `<div style="display:flex;gap:18px;align-items:center"><svg width="130" height="130" viewBox="0 0 42 42" style="flex:none">${circles}</svg><div class="dsl" style="flex:1;margin:0">${legend}</div></div>`;
    }
    return `<div class="toolbar"><h1>Clean up</h1><span class="chip on">Reclaimable <b class="num">${fmtBytes(total)}</b></span><span class="sp"></span>${bt("restart", "Scan again", "", { reload: "lostspace" })}</div>
<div class="arow"><div style="display:flex;flex-direction:column;gap:14px;min-width:0">
<div class="card"><div class="ch"><h2>Docker space</h2></div>${rows ? `<div class="gr h" ${cols}><span>Type</span><span class="r">Count</span><span class="r">Size</span><span class="r">Can be freed</span></div>${rows}` : empty("Nothing reported")}</div>
<div class="card"><div class="ch"><h2>Left behind</h2><span class="sub">No container has this name. Check before you delete.</span></div>${left || empty("Nothing left behind")}</div>
${used.length ? `<div class="card"><div class="ch"><h2>Keep</h2><span class="sub">Folders of apps that exist</span></div><div class="why" style="margin:0">${used.map((f) => esc(String(f.path).split("/").pop())).join(", ")}</div></div>` : ""}
<div class="card"><div class="ch"><h2>Commands to run yourself</h2></div>${cmds || empty("No commands")}</div></div>
<div class="side-s"><div class="card"><div class="ch"><h2>Space by type</h2></div>${donut}</div>${needsAgent("Cleaning from the app")}</div></div>`;
});
})();
