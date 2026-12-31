"use strict";
(function () {
const { esc, num, list, span, IC, bt, evRow, empty, failed, events: lines } = window.NM.kit;
window.NM.page("issues", function () {
    const NM = window.NM, now = Date.now() / 1000;
    const ago = (s) => (num(s) == null ? "not known" : span(Math.max(0, now - num(s))));
    const every = list(NM.view && NM.view.issues), off = every.filter(NM.handled);
    const issues = NM.openIssues().sort((a, b) => (a.level === "fail" ? 0 : 1) - (b.level === "fail" ? 0 : 1));
    const fails = issues.filter((i) => i.level === "fail").length;
    const top = `<div class="toolbar"><h1>Issues</h1><span class="chip">Faults <em class="num">${fails}</em></span><span class="chip">Warnings <em class="num">${issues.length - fails}</em></span><span class="chip">Handled <em class="num">${off.length}</em></span>${NM.workTag()}<span class="sp"></span>${issues.length > 1 ? bt("check", "Acknowledge all", "", { ui: "ackAll" }) : ""}${bt("restart", "Read again", "", { ui: "refresh" })}</div>`;
    if (!NM.connected()) return top + `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;
    const cards = issues.map((i) => {
        const cls = i.level === "fail" ? "fail" : "warn";
        const actions = list(i.actions).map((a, k) => bt(a.action === "log.tail" ? "file" : String(a.action || "").includes("restart") ? "restart" : "play", a.label, k === 0 ? "pri" : "", { act: a.action, target: a.target, label: a.label })).join("");
        const cmds = list(i.commands).map((c) => `<div class="cmdl"><span class="lbl">${esc(c.label)}</span><code>${esc(c.cmd)}</code></div>`).join("");
        return `<div class="card" data-issue="${esc(i.id)}"><div class="ch"><span class="ei ${cls}" style="width:30px;height:30px;border-radius:8px;display:grid;place-items:center;flex:none"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${IC.alert}</svg></span><h2>${esc(i.title)}</h2><span class="tag ${cls}">${i.level === "fail" ? "Fault" : "Warning"}</span><span class="sp"></span><span class="lbl num">open for ${ago(i.since)}</span></div><p class="why">${esc(NM.causeOf(i))}</p>${NM.followOf(i)}${actions || NM.v3() ? `<div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">${actions}${NM.changedBtn(i)}${NM.quiet(i)}</div>` : ""}${cmds}<div class="lbl" style="margin-top:12px">${NM.staleOf(i) && !NM.followOf(i) ? '<span class="tag warn">Older than your last action</span> ' : ""}Seen by ${esc(NM.sourceOf(i))}${num(i.last_good) == null ? "" : ", last good " + ago(i.last_good) + " ago"}</div></div>`;
    }).join("") || `<div class="card fine">${NM.logo("ok", 64)}<div><h2>Everything is fine</h2><span class="lbl">${off.length ? "What you handled is listed below and does not count." : "Nothing needs you."}</span></div></div>`;
    const quiet = off.length ? `<div class="card"><div class="ch"><h2>Handled by you</h2><span class="sub">Listed, but the app stays green</span></div>${off.map((i) => `<div class="hd" data-issue="${esc(i.id)}"><div class="ml2"><b>${esc(i.title)}</b><span>${esc(i.cause)}</span></div>${NM.handleRow(i)}</div>`).join("")}</div>` : "";
    const events = lines(list(NM.data().activity)).slice(0, 4).map((e) => evRow({ st: e.ok === true ? "ok" : e.ok === false ? "warn" : "info", i: e.ok === true ? "check" : e.ok === false ? "alert" : "info", tx: esc(e.text), src: esc(e.source), rel: esc(String(e.time || "").slice(5)) }, false)).join("") || empty("No activity yet");
    return `${top}<div class="arow"><div style="display:flex;flex-direction:column;gap:14px;min-width:0">${cards}${quiet}</div><div class="side-s"><div class="card log"><div class="ch"><h2>Latest activity</h2></div>${events}</div></div></div>`;
});
})();
