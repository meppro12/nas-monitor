"use strict";
/* NAS Monitor 4.2: every press is followed until its result is on the screen. "Started" is not a result.
   Restart of a service with an alert: restarted, then checked again, then "Fixed" or "Still failing". */
(function () {
const NM = window.NM, { esc, num, list, bt, ico, known } = NM.kit, N = window.NM_NAMES;
const jobs = new Map(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
NM.pace = { box: 1500, check: 4000, warm: 8000, boxMax: 90000, checkMax: 300000 };
const box = (n) => list(NM.data().containers).find((c) => c.name === n);
const issues = () => list(NM.view && NM.view.issues);
const secs = (j) => Math.round(((j.end || Date.now()) - j.start) / 1000);
const isDoctor = (i) => String(i.id || "").startsWith("doctor:");
const WORD = { "container.restart": ["Restarting", "Restarted"], "container.start": ["Starting", "Started"], "container.stop": ["Stopping", "Stopped"] };

/* ---------- on the screen ---------- */
const icon = (j) => (j.state === "run" ? '<span class="spin2"></span>' : `<span class="fo-i ${j.state}">${ico(j.state === "ok" ? "check" : j.state === "bad" ? "x" : "info")}</span>`);
function paint() {
    let h = document.getElementById("follow");
    if (!h) { h = document.createElement("div"); h.id = "follow"; h.setAttribute("role", "status"); document.getElementById("toasts").prepend(h); }
    NM.paint(h, [...jobs.values()].filter((j) => !j.hidden).map((j) => `<div class="fo ${j.state}">${icon(j)}<div class="ml2"><b>${esc(j.title)}</b><span>${esc(j.step)}</span></div><span class="lbl num">${secs(j)} s</span><button type="button" class="fo-x" aria-label="Close" data-ui="foClose" data-arg="${esc(j.key)}">${ico("x")}</button></div>`).join("") || "<i></i>", "f");
}
setInterval(() => { if ([...jobs.values()].some((j) => j.state === "run")) paint(); }, 1000);
NM.ui.foClose = (k) => { const j = jobs.get(k); if (j) { j.hidden = true; if (j.state !== "run") jobs.delete(k); } paint(); };
const say = (j, step) => { if (j.step === step) return; j.step = step; paint(); NM.draw(); };
const end = (j, state, step, title) => {
    j.state = state; j.end = Date.now(); j.step = step; if (title) j.title = title;
    paint(); NM.draw();
    if (state !== "bad") setTimeout(() => { if (jobs.get(j.key) === j) { jobs.delete(j.key); paint(); NM.draw(); } }, 9000);
};
/* the line inside the alert, and the word in the row of a container */
NM.followOf = (i) => {
    const j = [...jobs.values()].find((x) => x.issue === i.id || (x.doctor && isDoctor(i)));
    return j ? `<div class="fo in ${j.state}">${icon(j)}<div class="ml2"><b>${esc(j.title)}</b><span>${esc(j.step)}</span></div></div>` : "";
};
NM.working = (name) => { const j = [...jobs.values()].find((x) => x.target === name && x.state === "run" && x.busy); return j ? j.title.split(" ")[0].toLowerCase() : ""; };

/* ---------- the times and words of an alert ---------- */
const offset = () => (NM.data().system || {}).utc_offset_s;
const stamp = (i) => { const m = /(\d\d)\/(\d\d)\/(\d{4}) (\d\d:\d\d)/.exec(String(i.source || "")); return m ? N.here(`${m[3]}-${m[2]}-${m[1]} ${m[4]}`, offset()) : ""; };
NM.sourceOf = (i) => { const t = stamp(i); return t ? `Doctor, checked at ${t.slice(11)}` : i.source || "the server"; };
/* an action after the check: the alert may already be out of date */
NM.staleOf = (i) => { const t = stamp(i); return !!t && list(NM.data().activity).some((e) => e.source === "NAS Monitor action" && String(e.time) > t && /restart|started/i.test(String(e.text)) && !/doctor/i.test(String(e.text))); };
/* the Doctor sometimes gives only a torn piece of a log: said as it is, with the piece behind it */
NM.causeOf = (i) => { const c = String(i.cause || "").trim(); return isDoctor(i) && c && !/\s\S+\s/.test(c) ? `This check did not pass. The Doctor gave no clear reason, only: ${c}` : c || "No cause reported"; };

/* ---------- following ---------- */
async function boxDone(j, action, before) {
    const until = Date.now() + NM.pace.boxMax, stop = action === "container.stop";
    let seen = false;
    while (Date.now() < until) {
        await sleep(NM.pace.box);
        await NM.refresh();
        const c = box(j.target);
        if (!c) continue;
        if (stop) { if (c.state !== "running") return [true, "It is off"]; continue; }
        if (c.state === "running" && (action === "container.start" || !before.started || c.started !== before.started)) {
            if (c.health === "starting") { seen = true; say(j, "It runs, waiting for its own health check"); continue; }
            return c.health === "unhealthy" ? [false, "It runs, but its health check fails"] : [true, "It runs"];
        }
        if (c.state !== "running" && Date.now() - j.start > 15000) say(j, "Still " + (c.state || "off"));
    }
    return seen ? [true, "It runs, the health check needs longer"] : [false, stop ? "It still runs after 90 seconds" : "It did not come back within 90 seconds. Open its log."];
}
async function check(j, job, id, started) {
    const was = Object.fromEntries(issues().filter(isDoctor).map((i) => [i.id, i.source]));
    say(j, "Checking the server again");
    const read = () => num((NM.data().doctor || {}).at), first = read();
    let r = started ? { ok: true } : await NM.ask("job.run", job);
    for (let n = 0; (r.wait || r.busy) && n < 8; n++) { await sleep(NM.pace.warm); r = await NM.ask("job.run", job); }
    if (!r.ok) return ["info", "The check could not start: " + r.text];
    const until = Date.now() + NM.pace.checkMax;
    while (Date.now() < until) {
        await sleep(NM.pace.check);
        await NM.refresh();
        if (!NM.connected()) continue;
        const now = issues().filter(isDoctor);
        /* NAS Agent 3.2 says when the report was written; before that the alerts themselves show it */
        if (first != null && read() === first) continue;
        if (first != null && !id) { const o = now.filter((i) => !NM.handled(i)); return o.length ? ["bad", o.length + (o.length === 1 ? " problem: " : " problems: ") + o.map((i) => i.title).join(", ")] : ["ok", "No problems found"]; }
        if (id) {
            const i = now.find((x) => x.id === id);
            if (!i) return ["ok", "Checked again: this works now"];
            if (first != null || i.source !== was[id]) return ["bad", "Checked again: " + NM.causeOf(i)];
        } else if (Object.keys(was).some((k) => !now.some((i) => i.id === k)) || now.some((i) => i.source !== was[i.id])) { const o = now.filter((i) => !NM.handled(i)); return o.length ? ["bad", o.length + (o.length === 1 ? " problem: " : " problems: ") + o.map((i) => i.title).join(", ")] : ["ok", "No problems found"]; }
        else if (!Object.keys(was).length && Date.now() - j.start > 150000 * (NM.pace.check / 4000)) return ["ok", "No problem reported"];
    }
    return ["info", "No new result after 5 minutes. The next report of the Doctor will show it."];
}
const doctorJob = NM.doctorJob = () => { for (const i of issues()) { const a = list(i.actions).find((x) => x.action === "job.run"); if (a) return String(a.target); } const d = list(NM.view && NM.view.jobs).find((x) => x.runnable && /doctor/i.test(x.description || "")); return d ? String(d.id) : ""; };
const wait = (r) => { const m = /in (\d+) s/.exec(r.text || ""); return m ? `Done a moment ago. Possible again in ${m[1]} seconds.` : r.text || "Wait a minute"; };

/* begin() is called before the press goes out, so the screen answers at once; it gives back what to do with the answer */
NM.begin = function (action, target, label) {
    const w = WORD[action], doctor = action === "job.run" && target === doctorJob();
    if (!w && !doctor) return null;
    const key = action.split(".")[0] + " " + target, old = jobs.get(key);
    if (old && old.state === "run") { old.hidden = false; say(old, old.step); paint(); return "busy"; }
    const name = w ? known(target).title : "", alert = w ? issues().find((i) => list(i.actions).some((a) => a.action === action && a.target === target)) : null;
    const j = { key, target, title: w ? w[0] + " " + name : "Checking the server", step: w ? "Sent to the server" : "Asking the Doctor", state: "run", start: Date.now(), issue: alert ? alert.id : null, doctor, busy: !!w };
    const before = Object.assign({}, box(target));
    jobs.set(key, j);
    paint(); NM.draw();
    return async (r) => {
        if (!r.ok) { end(j, r.wait || r.busy ? "info" : "bad", r.wait ? wait(r) : r.text || "The server gave no reason", w ? label + (r.wait || r.busy ? "" : ": did not work") : "Doctor"); return; }
        if (doctor) {
            /* the press itself started the Doctor */
            const [s, t] = await check(j, target, null, true);
            end(j, s, t, s === "ok" ? "Server checked" : s === "bad" ? "Server checked" : "Doctor");
            return;
        }
        const [ok, t] = await boxDone(j, action, before);
        j.busy = false;
        if (!ok) { end(j, "bad", t, name + (action === "container.stop" ? " did not stop" : " does not run well")); return; }
        const d = doctorJob();
        if (alert && isDoctor(alert) && d && action !== "container.stop") {
            j.title = name + " " + w[1].toLowerCase();
            say(j, "It runs. Giving it a moment before the check");
            await sleep(NM.pace.warm);
            const [s, u] = await check(j, d, alert.id);
            end(j, s, u, s === "ok" ? "Fixed: " + alert.title : s === "bad" ? "Still failing: " + alert.title : name + " " + w[1].toLowerCase());
            return;
        }
        end(j, "ok", t + (alert ? ". The alert is closed." : ""), name + " " + w[1].toLowerCase());
    };
};
})();
