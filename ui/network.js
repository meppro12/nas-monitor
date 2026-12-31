"use strict";
(function () {
const { esc, num, list, fmtBytes, fmtRate, chart, sic, empty, failed, known } = window.NM.kit;
window.NM.page("network", function () {
    const NM = window.NM;
    const l = NM.live(), net = l.net || {}, disk = l.disk || {}, h = list(NM.points());
    const boxes = list(NM.data().containers).filter((c) => Array.isArray(c.ports) && c.ports.length);
    let html = `<div class="toolbar"><h1>Network</h1><span class="sp"></span>${NM.rangeSeg()}</div>`;
    if (!NM.connected()) return html + `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;
    const card = (title, aLabel, aValue, bLabel, bValue, aKey, bKey) => {
        let draw = empty("No history yet");
        if (h.length >= 2) {
            const a = h.map((r) => num(r[aKey]) || 0), b = h.map((r) => num(r[bKey]) || 0), max = Math.max(1, ...a, ...b) * 1.1;
            draw = chart({ w: 548, h: 200, L: 62, min: 0, max, ticks: [0, max / 4, max / 2, max * 3 / 4, max], fmt: (v) => fmtBytes(v), tip: (v) => fmtRate(v), t: h.map((r) => num(r.t)), xl: NM.axis(h, 5), series: [{ v: a, cls: "info", n: aLabel }, { v: b, cls: "d3", area: false, n: bLabel }] });
        }
        return `<div class="card go" data-ui="metric" data-arg="${aKey}" role="button" tabindex="0"><div class="ch"><h2>${title}</h2><span class="sp"></span>${NM.kit.ico("chev")}</div><div class="figs"><div><div class="big num">${aValue}</div><div class="lbl">${aLabel}</div></div><div><div class="big num">${bValue}</div><div class="lbl" style="color:var(--d3)">${bLabel}</div></div></div>${draw}</div>`;
    };
    html += `<div class="cols2">${card("Traffic", "Download", fmtRate(net.rx), "Upload", fmtRate(net.tx), "rx", "tx")}${card("Disk activity", "Read", fmtRate(disk.read), "Write", fmtRate(disk.write), "dr", "dw")}</div>`;
    html += NM.internet() + NM.clients();
    const rows = boxes.map((c) => `<div class="gr go" data-ui="detail" data-arg="${esc(c.name)}" data-peek="box:${esc(c.name)}" role="button" tabindex="0" style="--c:28px minmax(0,1fr) 200px">${sic(c.name)}<span>${esc(known(c.name).title)} <span class="mono lbl">${esc(c.name)}</span></span><span class="mono">${esc(c.ports.join(", "))}</span></div>`).join("");
    return html + `<div class="card"><div class="ch"><h2>Open ports</h2><span class="sub">Containers that can be reached from the network</span></div>${rows || empty("No published ports")}</div>`;
});
})();
