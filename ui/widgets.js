"use strict";
/* The widgets of 4.3.2: GPU, CPU, Memory, Temperature, Apps, Containers, Jobs. Each returns title, sub, right side and body, like the cards in dashboard.js.
   x holds what dashboard.js has already read. A missing reading says "No data", never 0. */
(function () {
const NM = window.NM, { esc, num, list, sic, known, empty, IC } = NM.kit;
/* icons: Lucide, ISC licence */
Object.assign(IC, {
    gpu: '<path d="M2 17h18a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2H2"/><path d="M2 21V3"/><path d="M7 17v3a1 1 0 0 0 1 1h5a1 1 0 0 0 1-1v-3"/><circle cx="16" cy="11" r="2"/><circle cx="8" cy="11" r="2"/>',
    cpu: '<path d="M12 20v2M12 2v2M17 20v2M17 2v2M2 12h2M2 17h2M2 7h2M20 12h2M20 17h2M20 7h2M7 20v2M7 2v2"/><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8" rx="1"/>',
    memory: '<path d="M12 12v-2M12 18v-2M16 12v-2M16 18v-2M2 11h1.5M20 18v-2M20.5 11H22M4 18v-2M8 12v-2M8 18v-2"/><rect x="2" y="6" width="20" height="10" rx="2"/>',
    temperature: '<path d="M14 4v10.54a4 4 0 1 1-4 0V4a2 2 0 0 1 4 0Z"/>',
});
NM.widgets = function (x) {
    const value = (v, unit) => (v == null ? '<div class="big num">No data</div>' : `<div class="big num">${v}<span class="unit">${unit}</span></div>`);
    const small = (title, note, v, unit, key, cls) => [title, "", `<span class="lbl num">${note}</span>`, `<div class="wg go" data-ui="metric" data-arg="${key}" data-peek="metric:${key}" role="button" tabindex="0">${value(v, unit)}<div class="spark">${x.graph(key, cls)}</div></div>`];
    const wide = () => {
        const g = x.gpu, cell = (v, unit, label) => `<div>${value(v, unit)}<span class="lbl">${label}</span></div>`;
        const more = g ? cell(x.bytes(g.mem_used), "", "of " + x.bytes(g.mem_total)) + (num(g.temp) == null ? "" : cell(Math.round(num(g.temp)), "C", "Temperature")) : "";
        return ["GPU", g && g.name ? esc(g.name) : "", NM.rangeSeg(), `<div class="wg go" data-ui="metric" data-arg="gpu" data-peek="metric:gpu" role="button" tabindex="0"><div class="wrow">${cell(g ? x.whole(g.util) : null, "%", "Load")}${more}</div><div class="spark">${x.graph("gpu", "d3")}</div></div>`];
    };
    const bad = (c) => x.rank(c) < 2, count = (n) => x.every.filter((c) => x.rank(c) === n).length;
    return {
        gpu: () => (x.L.w("gpu") > 1 ? wide() : small("GPU", x.gpuNote, x.gpu ? x.whole(x.gpu.util) : null, "%", "gpu", "d3")),
        cpu: () => small("CPU", x.cpuNote, x.whole(x.l.cpu), "%", "cpu", "info"),
        memory: () => small("RAM", num(x.mem.total) == null ? "" : "of " + x.bytes(x.mem.total), num(x.mem.used) == null ? null : x.bytes(x.mem.used), "", "mem", "acc"),
        temperature: () => small("Temperature", x.tempNote, x.temp, "C", "temp", "ok"),
        apps: () => {
            const room = x.L.w("apps") * 2 * Math.max(1, Math.floor((x.L.px("apps") - 62) / 92)), few = x.boxes.length > room ? room : x.boxes.length;
            const tiles = x.boxes.slice(0, few).map((c) => `<div class="apx${bad(c) ? " bad" : ""}" data-ui="detail" data-arg="${esc(c.name)}" data-peek="box:${esc(c.name)}" role="button" tabindex="0">${sic(c.name)}<span class="an">${esc(known(c.name).title)}</span></div>`).join("");
            const rest = x.boxes.length > few ? `<button type="button" class="more" data-page="containers">Show ${x.boxes.length - few} more</button>` : "", n = x.every.filter(bad).length;
            return ["Apps", "", `<span class="lbl">${!x.boxes.length ? "" : n ? n + " with a problem" : "all fine"}</span>`, x.boxes.length ? `<div class="apps">${tiles}</div>${rest}` : empty("No containers reported")];
        },
        containers: () => ["Containers", "", "", x.every.length ? `<div class="wg go" data-page="containers" role="button" tabindex="0">${value(x.every.filter((c) => c.state === "running").length, "running")}<div class="kvs"><span>Stopped</span><b>${count(0)}</b><span>Unhealthy</span><b>${count(1)}</b></div></div>` : empty("No containers reported")],
        jobs: () => {
            const cron = list((x.d.jobs || {}).cron), when = (window.NM_NAMES || {}).when || ((s) => s);
            return ["Jobs", cron.length ? String(cron.length) : "", '<a class="lbl" href="#" data-page="jobs">All jobs</a>', cron.slice(0, x.fit("jobs", 44, 48)).map((c) => `<div class="mini"><span class="ml"><b>${esc(c.description)}</b><small>${esc(when(c.schedule))}</small></span><span class="tag ${c.enabled ? "ok" : "mute"}">${c.enabled ? "On" : "Off"}</span></div>`).join("") || empty("No scheduled jobs")];
        },
    };
};
})();
