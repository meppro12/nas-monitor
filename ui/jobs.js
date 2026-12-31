"use strict";
(function () {
const { esc, num, list, bt, empty, failed } = window.NM.kit, { when } = window.NM_NAMES;
window.NM.page("jobs", function () {
    const NM = window.NM, j = NM.data().jobs || {}, cron = list(j.cron), snaps = list(j.snapshot_tasks), scrubs = list(j.scrub_tasks);
    const runnable = list(NM.view && NM.view.jobs).filter((x) => x.runnable === true).map((x) => x.id);
    const checks = j.watchdog && typeof j.watchdog === "object" ? Object.entries(j.watchdog).filter((e) => e[1] && typeof e[1] === "object") : [];
    const night = num((j.night_jobs || {}).age_hours);
    /* the server starts jobs by its own clock */
    const clock = () => {
        const o = num((NM.data().system || {}).utc_offset_s);
        if (o == null) return "";
        const d = Math.round(o / 60 + new Date().getTimezoneOffset());
        return d ? `The server clock is ${Math.abs(d) % 60 ? Math.abs(d) + " min" : Math.abs(d) / 60 + " h"} ${d > 0 ? "ahead of" : "behind"} this laptop: jobs start ${d > 0 ? "earlier" : "later"} than shown` : "";
    };
    const state = (on) => (on ? '<span class="tag ok">On</span>' : '<span class="tag mute">Off</span>');
    const top = `<div class="toolbar"><h1>Jobs</h1><span class="sp"></span>${night == null ? "" : `<span class="lbl">Night jobs finished ${Math.round(night)} h ago</span>`}</div>`;
    if (!NM.connected()) return top + `<div class="card">${failed((NM.view && NM.view.agent && NM.view.agent.error) || "No answer", { ui: "refresh" })}</div>`;
    const row = (cols, cells, head) => `<div class="gr${head ? " h" : ""}" style="--c:${cols}">${cells.join("")}</div>`;
    const cell = (t, cls) => `<span class="${cls || ""}">${t}</span>`;
    const pass = checks.filter((e) => e[1].ok).length;
    const w = "170px 80px minmax(0,1fr) 150px", s = "minmax(0,1fr) 210px 80px 110px", t = "minmax(0,1fr) 140px 50px";
    const watchdog = checks.length ? row(w, [cell("Check"), cell("Result"), cell("Detail"), cell("Last run", "r")], true) + checks.map((e) => row(w, [cell(esc((e[0][0] || "").toUpperCase() + e[0].slice(1).replace(/_/g, " "))), cell(e[1].ok ? '<span class="tag ok">Pass</span>' : '<span class="tag fail">Fail</span>'), cell(esc(e[1].text), "lbl wrap"), cell(esc(e[1].time || "not known"), "lbl r num")])).join("") : empty("No checks reported");
    const jobs = cron.length ? row(s, [cell("Job"), cell("Schedule"), cell("State"), cell("")], true) + cron.map((c) => row(s, [cell(esc(c.description)), `<span class="num" title="${esc(c.schedule)}">${esc(when(c.schedule))}</span>`, cell(state(c.enabled)), `<div class="acts">${runnable.includes(c.id) ? bt("play", "Run now", "", { act: "job.run", target: String(c.id), label: c.description }) : ""}</div>`])).join("") : empty("No scheduled jobs");
    const snapRows = snaps.map((x) => row(t, [cell(esc(x.dataset)), cell("kept " + esc(x.lifetime || "not known"), "lbl"), cell(state(x.enabled))])).join("") || empty("No tasks");
    const scrubRows = scrubs.map((x) => row(t, [cell(esc(x.pool)), cell(num(x.threshold_days) == null ? "not known" : "every " + num(x.threshold_days) + " days", "lbl"), cell(state(x.enabled))])).join("") || empty("No tasks");
    return `${top}<div class="card"><div class="ch"><h2>Watchdog</h2>${checks.length ? `<span class="${pass === checks.length ? "tag ok" : "tag fail"}">${pass} of ${checks.length} pass</span>` : ""}</div>${watchdog}</div>
<div class="card"><div class="ch"><h2>Scheduled jobs</h2><span class="sub">${clock()}</span></div>${jobs}</div>
<div class="cols2"><div class="card"><div class="ch"><h2>Snapshots</h2></div>${snapRows}</div><div class="card"><div class="ch"><h2>Scrubs</h2></div>${scrubRows}</div></div>`;
});
})();
