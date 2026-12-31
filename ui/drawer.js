"use strict";
(function () {
const { esc, num, list, fmtBytes, bt, ib, sic, loading, empty, failed, needsAgent, known } = window.NM.kit;
window.NM.ui.detail = function (name) {
    const NM = window.NM, layer = document.getElementById("layer"), c = list(NM.data().containers).find((x) => x.name === name);
    if (!c) {
        layer.innerHTML = `<div class="scrim" data-ui="close"></div><aside class="drawer">${empty("This container no longer exists.")}<div>${bt("x", "Close", "", { ui: "close" })}</div></aside>`;
        return;
    }
    const r = NM.read("logtail", name), run = c.state === "running";
    const state = esc((run && c.health) || c.state || "not known");
    const tag = !run ? "tag fail" : c.health === "unhealthy" ? "tag warn" : "tag ok";
    const buttons = run
        ? bt("restart", "Restart", "", { act: "container.restart", target: name, label: "Restart " + name }) + bt("stop", "Stop", "", { act: "container.stop", target: name, label: "Stop " + name })
        : bt("play", "Start", "pri", { act: "container.start", target: name, label: "Start " + name });
    const pairs = [
        ["Image", `<span class="m">${esc(c.image)}</span>`],
        ["Status", esc(c.status || "not known")],
        ["Ports", esc((Array.isArray(c.ports) ? c.ports : []).join(", ") || "none")],
        ["Project", esc(c.project || "none")],
        ["Restarts", num(c.restarts) == null ? "not known" : num(c.restarts)],
        ["Started", c.started ? esc(String(c.started).slice(0, 16).replace("T", " ")) : "not known"],
        ["CPU", num(c.cpu) == null ? "none" : num(c.cpu).toFixed(1) + " %"],
        ["Memory", num(c.mem) == null ? "none" : fmtBytes(c.mem)],
        ...(NM.v3() ? [["Restart policy", esc(c.policy || "none")], ["Networks", esc((Array.isArray(c.networks) ? c.networks : []).join(", ") || "none")], ["Data", list(c.mounts).map((m) => `<span class="m">${esc(m.type === "volume" ? "volume " + m.name : m.source)}</span>`).join("<br>") || "none"]] : []),
    ].map((p) => `<span>${p[0]}</span><span>${p[1]}</span>`).join("");
    const log = r.loading ? loading() : r.ok ? `<pre style="font:inherit;white-space:pre-wrap;overflow-wrap:anywhere">${esc(r.text)}</pre>` : failed(r.error || "No log", { reload: "logtail", arg: name });
    NM.paint(layer, `<div class="scrim" data-ui="close"></div>
<aside class="drawer" data-name="${esc(name)}" aria-label="Container">
<div class="dh">${sic(name)}<div style="flex:1;min-width:0"><h2>${esc(known(name).title)}</h2><span class="mono lbl" style="white-space:normal;overflow-wrap:anywhere">${esc(name)}</span></div><span class="${tag}">${state}</span>${ib("x", "Close", "", { ui: "close" })}</div>
<div style="display:flex;gap:8px;flex-wrap:wrap">${buttons}${NM.openMore(c)}${NM.boxMore(c)}</div>
${NM.bars(name) ? `<div style="display:flex;gap:12px;align-items:center">${NM.bars(name)}<span class="lbl num">${NM.upPct(name)} in 24 hours</span></div>` : ""}
${NM.boxGuard(c)}<div class="dkv">${pairs}</div>
<div class="lg"><div class="lgh"><b style="font-size:13px;font-weight:600">Log</b><span class="lbl">last lines</span></div><div class="lgb">${log}</div></div>
${NM.v3() ? "" : needsAgent("Volumes, networks and restart policy")}</aside>`, "box:" + name);
    if (r.loading) setTimeout(() => {
        const open = layer.querySelector(".drawer");
        if (open && open.dataset.name === name) NM.ui.detail(name);
    }, 400);
};
})();
