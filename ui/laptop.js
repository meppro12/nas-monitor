"use strict";
(function () {
const { esc, list, IC, loading, empty } = window.NM.kit;
window.NM.page("laptop", function () {
    const NM = window.NM, v = NM.view && NM.view.laptop;
    if (v == null) return `<div class="toolbar"><h1>Laptop</h1></div><div class="card">${loading()}</div>`;
    const items = list(v), bad = items.filter((i) => i.level !== "ok").length;
    const cols = 'style="--c:28px 260px 110px minmax(0,1fr)"', words = { ok: "OK", warn: "Warning", fail: "Problem" };
    const rows = items.map((i) => {
        const cls = words[i.level] ? i.level : "warn";
        return `<div class="gr" ${cols}><span class="ei ${cls}" style="width:26px;height:26px;border-radius:7px;display:grid;place-items:center"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${cls === "ok" ? IC.check : IC.alert}</svg></span><span>${esc(i.title)}</span><span><span class="tag ${cls}">${words[cls]}</span></span><span class="lbl">${esc(i.detail)}</span></div>`;
    }).join("");
    return `<div class="toolbar"><h1>Laptop</h1><span class="chip">OK <em class="num">${items.length - bad}</em></span><span class="chip">Needs attention <em class="num">${bad}</em></span></div>
<div class="card"><div class="ch"><h2>Checks on this laptop</h2></div>${rows ? `<div class="gr h" ${cols}><span></span><span>Check</span><span>State</span><span>Detail</span></div>${rows}` : empty("No checks yet. Add a program, a folder or a scheduled task below.")}</div>
${NM.ownChecks()}`;
});
})();
