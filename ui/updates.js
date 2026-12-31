"use strict";
(function () {
const { esc, list, bt, sic, loading, empty, failed, needsAgent, known } = window.NM.kit;
window.NM.page("updates", function () {
    if (window.NM.v3 && window.NM.v3()) return window.NM.updates3();
    const NM = window.NM, r = NM.read("apps");
    if (r.loading || r.error) return `<div class="toolbar"><h1>Updates</h1></div><div class="card">${r.loading ? loading() : failed(r.error, { reload: "apps" })}</div>`;
    const apps = list(r.truenas).slice().sort((a, b) => (b.upgrade ? 1 : 0) - (a.upgrade ? 1 : 0) || String(a.name || "").localeCompare(String(b.name || "")));
    const n = apps.filter((a) => a.upgrade).length, version = (NM.data().system || {}).version;
    const cols = 'style="--c:28px minmax(0,1fr) 120px 140px 150px"';
    const rows = apps.map((a) => `<div class="gr" ${cols}>${sic(a.name)}<span title="${esc(a.name)}">${esc(known(a.name).title)}</span><span class="${a.state === "RUNNING" ? "t-ok" : "t-warn"}">${esc(String(a.state || "not known").toLowerCase())}</span><span class="mono">${esc(a.version || "not known")}</span><span>${a.upgrade ? '<span class="tag info">Update available</span>' : '<span class="t-mute">Up to date</span>'}</span></div>`).join("");
    return `<div class="toolbar"><h1>Updates</h1><span class="chip on">${n} available</span><span class="sp"></span>${bt("restart", "Check again", "", { reload: "apps" })}</div>
<div class="card"><div class="ch"><h2>TrueNAS system</h2></div><div class="gr" style="--c:28px minmax(0,1fr) 200px">${sic("truenas")}<span>TrueNAS</span><span class="mono r">${esc(version || "not known")}</span></div></div>
<div class="card"><div class="ch"><h2>TrueNAS apps</h2><span class="sub">${apps.length} installed</span></div>${rows ? `<div class="gr h" ${cols}><span></span><span>Name</span><span>State</span><span>Version</span><span>Update</span></div>${rows}` : empty("No apps reported")}</div>
${needsAgent("Container image updates")}${needsAgent("Installing updates")}`;
});
})();
