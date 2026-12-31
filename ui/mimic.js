"use strict";
/* The head of the dashboard: the state in one sentence, and the server as a single line diagram.
   Supply, busbar, one feeder per part of the server. A fault trips the breaker of its feeder. */
(function () {
const NM = window.NM, { esc, num, list, span, fmtBytes, fmtRate, known } = NM.kit;
/* which feeder an alert belongs to; the rest belongs to the containers */
const WHERE = [[/^(limit:cpu|limit:temp)/, "cpu"], [/^(ram|mem|swap)/i, "mem"], [/^(pool|poolfull|disk|rising)/, "pool"], [/^(dns|internet)/, "net"], [/^(backup)/, "bak"], [/^truenas:/, "sys"]];
const seat = (i) => (WHERE.find((w) => w[0].test(String(i.id))) || [0, /memory/i.test(String(i.title)) && !/^limit:box/.test(String(i.id)) ? "mem" : "box"])[1];
/* circuit breaker, IEC 60617: a cross on the fixed contact, the blade below it. Open when the feeder has a fault */
const breaker = (open) => `<svg class="sy" viewBox="0 0 24 46" aria-hidden="true"><path d="M12 0v14M8 10l8 8M16 10l-8 8M12 34v12"/><path class="ds" d="M12 34v12"/><path class="bl" d="M12 34 ${open ? "3 17" : "12 14"}"/>${open ? "" : '<path class="fl" d="M12 0v46"/>'}</svg>`;
const inline = (open) => `<svg class="sy" viewBox="0 0 64 20" aria-hidden="true"><path d="M0 10h22M18 6l8 8M26 6l-8 8M42 10h22"/><path class="bl" d="M42 10 ${open ? "25 1" : "22 10"}"/>${open ? "" : '<path class="fl" d="M0 10h64"/>'}</svg>`;
const ICON = { cpu: "cpu", mem: "memory", pool: "storage", box: "box", net: "net", bak: "shield", sys: "dl" };
Object.keys(ICON).forEach((k) => { const n = ICON[k]; Object.defineProperty(ICON, k, { get: () => (NM.kit.IC[n] ? NM.kit.ico(n) : "") }); });
const ago = (s) => span(Math.max(0, Date.now() / 1000 - s));
NM.mimic = function () {
    const d = NM.data(), l = NM.live(), up = NM.connected(), open = NM.openIssues().sort((a, b) => (a.level === "fail" ? 0 : 1) - (b.level === "fail" ? 0 : 1)), m = l.mem || {}, net = l.net || {};
    const at = {};
    open.forEach((i) => { const s = seat(i); if (!at[s]) at[s] = i; });
    const boxes = list(d.containers), run = boxes.filter((c) => c.state === "running").length, pool = list((d.storage || {}).pools).find((p) => !/^boot/.test(p.name));
    const inet = NM.v31() && up ? NM.readEvery("internet", null, 30) : null, now = inet && inet.now, bk = NM.v32() && up ? NM.readEvery("backup", null, 300) : null, f = bk && bk.ok ? NM.backupFacts(bk) : null;
    const u = NM.v3() && up ? NM.readEvery("updates", null, 120) : null, wait = u ? list(u.apps).filter((a) => a.upgrade && !a.ignored).length + list(u.containers).filter((c) => c.status === "update" && !c.ignored && !/^ix-/.test(c.name)).length : null;
    const pc = (v) => (num(v) == null ? "not known" : Math.round(num(v)) + '<span class="unit">%</span>'), big = (t) => { const p = String(t).split(" "); return p.length === 2 ? p[0] + `<span class="unit">${p[1]}</span>` : t; };
    /* load: how full the feeder is, 0 to 100; the current runs faster when it is high */
    const feeder = (key, name, page, value, sub, load) => {
        const i = at[key], s = !up ? "dead" : i ? (i.level === "fail" ? "open" : "warn") : "";
        const q = up && num(load) != null ? Math.min(100, Math.max(0, num(load))) : null;
        const lamp = !up ? "var(--border-strong)" : s === "open" ? "var(--fail)" : s ? "var(--warn)" : "var(--ok)";
        return `<button type="button" class="fd ${s}" data-page="${i ? "issues" : page}" data-feeder="${key}" style="--l:${lamp};--t:${q == null ? 2.6 : (3.2 - q * 0.024).toFixed(2)}s" title="${esc(i ? i.title + ". " + NM.causeOf(i) : name)}">${breaker(s === "open")}<span class="pt"></span><span class="pl"><span class="n">${ICON[key]}${name}</span><span class="v num">${up ? value : "off"}</span><span class="s">${up ? (i ? esc(i.title) : sub) : "no reading"}</span>${q == null ? "" : `<span class="ld"><b style="width:${q.toFixed(0)}%"></b></span>`}</span></button>`;
    };
    const supply = (name, v, bad, last) => `<button type="button" data-page="network"><span class="lamp" style="--l:${bad == null ? "var(--border-strong)" : bad ? "var(--fail)" : "var(--ok)"}"></span>${name}<em class="num">${v}</em></button>${last ? "" : `<i class="${bad ? "open" : ""}">${inline(bad)}</i>`}`;
    const ms = (v) => (num(v) == null ? "" : (num(v) < 10 ? num(v).toFixed(1) : Math.round(num(v))) + " ms");
    const first = open[0], s = NM.state();
    const say = !(NM.view && NM.view.agent) ? "Reading the server" : !up ? "The server does not answer" : !first ? "Everything runs" : first.title + (open.length > 1 ? ` and ${open.length - 1} more` : "");
    const under = !up ? "Away from home without the VPN, or the server is off." : [first && num(first.since) ? `First seen ${ago(num(first.since))} ago` : "", NM.view.at ? "Read at " + new Date(NM.view.at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }) : ""].filter(Boolean).join(". ");
    const head = `<div><h1>${first && up ? `<button type="button" class="who" data-page="issues">${esc(say)}</button>` : say}</h1><p>${under}</p></div>`;
    const temp = num(l.temp), free = pool && num(pool.free);
    return { head, line: `<section class="sld" aria-label="The server as a single line diagram"><div class="sup ${up ? "" : "dead"}">${supply("Internet", now ? (num(now.internet) == null ? "no answer" : ms(now.internet)) : "", now ? num(now.internet) == null : null)}${supply("Router", now ? (num(now.router) == null ? "no answer" : ms(now.router)) : "", now ? num(now.router) == null : null)}${supply(esc((d.system || {}).hostname || "Server"), num((d.system || {}).uptime_s) == null ? "" : "on for " + span(d.system.uptime_s), up ? s === "off" : true, true)}</div>
<div class="drop"></div><div class="bus ${up ? "live" : "dead"}"></div><div class="fds ${up ? "" : "dead"}">
${feeder("cpu", "Processor", "performance", pc(l.cpu), temp == null ? "temperature not known" : Math.round(temp) + " C", num(l.cpu))}
${feeder("mem", "Memory", "performance", big(num(m.used) == null ? "not known" : fmtBytes(m.used)), num(m.total) == null ? "" : "of " + fmtBytes(m.total), num(m.total) && num(m.used) != null ? 100 * m.used / m.total : null)}
${feeder("pool", "Pool" + (pool ? " " + esc(pool.name) : ""), "storage", pool ? pc(pool.cap) : "not known", free == null ? "" : fmtBytes(free) + " free", pool ? num(pool.cap) : null)}
${feeder("box", "Containers", "containers", boxes.length ? String(run) : "not known", boxes.length ? "of " + boxes.length + " run" : "", boxes.length ? 100 * run / boxes.length : null)}
${feeder("net", "Network", "network", big(fmtRate(net.rx)), num(net.tx) == null ? "" : "sends " + fmtRate(net.tx))}
${feeder("bak", "Backup", "backups", f ? (f.last ? big(ago(f.last).split(" ").slice(0, 2).join(" ")) : "None") : bk && bk.loading ? "reading" : "not known", f ? (f.last ? "since the last copy outside" : "copied outside the server") : NM.v32() ? "" : "needs NAS Agent 3.2")}
${feeder("sys", "Updates", "updates", wait == null ? "not known" : String(wait), wait == null ? "" : wait === 1 ? "is waiting" : "are waiting")}
</div></section>` };
};
})();
