"use strict";
/* The 4.3.2 design on every page: an icon beside each page and card title. One place, so a new page gets it too.
   Loaded after live.js and before the pages. */
(function () {
const NM = window.NM, { IC, ico } = NM.kit;
const PAGE = { issues: "issues", performance: "perf", storage: "storage", backups: "shield", containers: "box", network: "net", jobs: "jobs", cleanup: "clean", updates: "dl", laptop: "laptop", log: "log", settings: "set" };
/* first match wins; a title nobody listed shows without an icon */
const CARD = [
    [/^Processor|^Uses most processor/, "cpu"], [/^Memory|^Uses most memory|^RAM/, "memory"], [/^Graphics/, "gpu"], [/^Temperature/, "temperature"],
    [/^Internet|^Traffic/, "net"], [/^Disk|^Datasets|^Your folders|^Pool|^Storage|^Space/, "storage"], [/^Connected/, "laptop"], [/^Open ports|^Docker|^Containers/, "box"],
    [/^Outages|^Alerts|^Open problems|^The server does not/, "alert"], [/^Watchdog|^Checks/, "doctor"], [/^Scheduled|^Every week/, "jobs"], [/^Snapshots|^Dated/, "snap"], [/^Scrubs/, "scan"],
    [/^Copies|^Backups|^Everything is fine/, "shield"], [/^TrueNAS|^Updates/, "dl"], [/^Left behind|^Kept|^Keep$/, "trash"], [/^Commands/, "file"], [/^Events|^Latest|^What changed/, "log"],
    [/^Notices/, "bell"], [/^Your own names/, "file"], [/^Settings file/, "ext"], [/^Add a check/, "plus"], [/^Server|^Window|^Your limits|^NAS Monitor/, "set"], [/^Handled/, "check"], [/^Starts again/, "restart"],
];
const mark = (title) => { const hit = CARD.find((c) => c[0].test(title)); return hit && IC[hit[1]] ? `<span class="hi" aria-hidden="true">${ico(hit[1])}</span>` : ""; };
function dress(name, html) {
    if (typeof html !== "string" || !PAGE[name]) return html;
    return html.replace('<div class="toolbar"><h1>', `<div class="toolbar"><span class="pgi" aria-hidden="true">${ico(PAGE[name])}</span><h1>`)
        .replace(/<div class="ch"><h2>([^<]+)<\/h2>/g, (all, title) => `<div class="ch">${mark(title)}<h2>${title}</h2>`);
}
const page = NM.page;
/* without a server address every page but Settings and Laptop is the welcome */
NM.page = (name, draw) => page(name, function () {
    const first = NM.prefs && NM.prefs.agent === "" && !["settings", "laptop", "panel"].includes(name);
    return first ? NM.welcome() : dress(name, draw.apply(this, arguments));
});
})();
