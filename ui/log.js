"use strict";
(function () {
const { esc, list, ico, evRow, loading, empty, failed, needsAgent, bt, events: lines } = window.NM.kit;
const s = { chip: "all", q: "" };
const TEST = { all: () => true, faults: (e) => e.ok === false, actions: (e) => !!e.action || /action/i.test(e.source || ""), restarts: (e) => /restart/i.test((e.action || "") + " " + (e.text || "")) };
function events() {
    const NM = window.NM, q = s.q.trim().toLowerCase();
    const all = lines(list(NM.data().activity)).filter(TEST[s.chip]).filter((e) => !q || (String(e.text) + " " + String(e.source)).toLowerCase().includes(q));
    let html = "", last = "";
    all.forEach((e) => {
        const day = String(e.time || "").slice(0, 10);
        if (day !== last) { html += `<div class="day">${esc(day)}</div>`; last = day; }
        html += evRow({ st: e.ok === true ? "ok" : e.ok === false ? "warn" : "info", i: e.ok === true ? "check" : e.ok === false ? "alert" : "info", tx: esc(e.text), src: esc(e.source), rel: esc(String(e.time || "").slice(11)) }, true);
    });
    if (html) return html;
    if (!NM.connected()) return failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" });
    return empty(s.chip === "all" && !q ? "No activity yet" : "No event matches");
}
window.NM.ui.closeTail = () => { window.NM.logName = null; window.NM.draw(); };
window.NM.ui.logChip = (c) => { s.chip = c; window.NM.draw(); };
document.addEventListener("input", (e) => { if (e.target.id === "lFilter") { s.q = e.target.value; const el = document.getElementById("lBody"); if (el) el.innerHTML = events(); } });
window.NM.page("log", function () {
    const NM = window.NM, all = lines(list(NM.data().activity)), hist = NM.read("history"), name = NM.logName, tail = name ? NM.read("logtail", name) : null;
    const chip = (id, label) => `<button type="button" class="chip ${s.chip === id ? "on" : ""}" aria-pressed="${s.chip === id}" data-ui="logChip" data-arg="${id}">${label}<em class="num">${all.filter(TEST[id]).length}</em></button>`;
    let html = `<div class="toolbar"><h1>Log</h1><div class="chips">${chip("all", "All")}${chip("faults", "Faults")}${chip("actions", "Actions")}${chip("restarts", "Restarts")}</div><span class="sp"></span><label class="search">${ico("search")}<input id="lFilter" type="text" placeholder="Search events" value="${esc(s.q)}" autocomplete="off" aria-label="Search events"></label></div>`;
    if (name) {
        let body = "";
        if (tail.loading) body = loading();
        else if (tail.ok) body = `<div class="lg" style="max-height:320px"><div class="lgb"><pre style="font:inherit;white-space:pre-wrap;overflow-wrap:anywhere">${esc(tail.text)}</pre></div></div>`;
        else body = failed(tail.error || "No log", { reload: "logtail", arg: name });
        html += `<div class="card"><div class="ch"><h2>${esc(name)}</h2><span class="sub">container log</span><span class="sp"></span>${bt("x", "Close log", "", { ui: "closeTail" })}</div>${body}</div>`;
    }
    let alerts = "";
    if (hist.loading) alerts = loading();
    else if (hist.error) alerts = failed(hist.error, { reload: "history" });
    else alerts = list(hist.alerts).map((a) => `<div class="ev" style="grid-template-columns:1fr auto"><div class="tx">${esc(a.text)}<small>${esc(a.source)}</small></div><span class="tm num">${esc(String(a.at || "").replace("T", " "))}</span></div>`).join("") || empty("No alerts");
    return html + `<div class="arow"><div class="card log full"><div class="ch"><h2>Events</h2><span class="sub">Newest first</span></div><div id="lBody">${events()}</div></div><div class="side-s"><div class="card"><div class="ch"><h2>Alerts</h2></div>${alerts}</div>${NM.v3 && NM.v3() ? "" : needsAgent("Acknowledge and snooze")}</div></div>`;
});
})();
