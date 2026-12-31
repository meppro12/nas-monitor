"use strict";
/* Add widget gallery and the four ready sizes. Used by editmode.js. */
(function () {
const NM = window.NM, { esc, ico } = NM.kit;
const SIZE = { S: [1, 2], M: [2, 2], L: [2, 4], XL: [4, 4] };
const ABOUT = {
    system: ["perf", "CPU, RAM, temperature and GPU"], storage: ["storage", "Space used on the pool"], network: ["net", "Download and upload"], services: ["box", "Every service, last 24 hours"], activity: ["log", "What happened last"],
    issues: ["issues", "What needs you now"], disks: ["disk", "Health and temperature"], updates: ["dl", "Apps with a new version"], snapshots: ["snap", "Snapshots by dataset"], top: ["perf", "Containers by memory"], internet: ["net", "Line and router"], backups: ["shield", "Last backups"],
    gpu: ["gpu", "Load, memory, temperature"], cpu: ["cpu", "Load of the processor"], memory: ["memory", "Memory in use"], temperature: ["temperature", "Processor temperature"], apps: ["grid", "Your apps as icons"], containers: ["box", "Running, stopped, unhealthy"], jobs: ["jobs", "Scheduled jobs"],
};
NM.gallery = {
    list: (ids, names) => (ids.length ? `<div class="lbl">Add a widget</div><div class="gal" role="group" aria-label="Add a widget">${ids.map((c) => { const a = ABOUT[c] || ["plus", ""]; return `<button type="button" class="gi" data-ui="cardAdd" data-arg="${c}" title="Add ${esc(names[c])}">${ico(a[0])}<span><b>${esc(names[c])}</b><small>${a[1]}</small></span></button>`; }).join("")}</div>` : '<div class="lbl">Every widget is on the dashboard</div>'),
    sizes: (id, w, h) => `<span class="szs" role="group" aria-label="Size">${Object.keys(SIZE).map((k) => { const on = SIZE[k][0] === w && SIZE[k][1] === h; return `<button type="button" class="${on ? "on" : ""}" aria-pressed="${on}" data-ui="cardSize" data-arg="${id}:${k}" title="${SIZE[k][0]} wide, ${SIZE[k][1]} high">${k}</button>`; }).join("")}</span>`,
    size: (k) => SIZE[k],
    icon: (id) => (ABOUT[id] ? `<span class="hi" aria-hidden="true">${ico(ABOUT[id][0])}</span>` : ""),
};
})();
