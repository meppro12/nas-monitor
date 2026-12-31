"use strict";
/* What belongs to one person: the first start, own names, laptop checks, the update folder, and one file that carries it all. */
(function () {
const NM = window.NM, { esc, bt, ib, list, ico, empty } = NM.kit;
const $ = (id) => document.getElementById(id), val = (id) => ($(id) ? $(id).value.trim() : "");
const pref = (k, d) => ((NM.prefs || {})[k] == null ? d : NM.prefs[k]);

/* ---------- first start ---------- */
NM.welcome = () => `<div class="hello"><div class="card">${NM.logo("ok", 72)}<h1>Welcome to NAS Monitor</h1><p>It shows how your server is doing: storage, containers, backups, temperatures, and what needs you.</p>
<ol><li><b>Install NAS Agent on the server.</b><span>A small program that reads the server and answers only to your access code. Its guide is in the folder "agent" of the project.</span></li><li><b>Type its address and access code.</b><span>Only an address at home or on a VPN is accepted. The code is kept in Windows Credential Manager.</span></li></ol>
<div class="set"><label for="wAgent">Server address<small>With the port of NAS Agent</small></label><input id="wAgent" type="text" placeholder="http://192.168.1.10:30580" spellcheck="false"><label for="wKey">Access code<small>Shown by nas-agent --init</small></label><input id="wKey" type="password" autocomplete="off"></div>
<div class="acts2">${bt("check", "Connect", "pri", { ui: "connect" })}${bt("ext", "Use a settings file", "", { ui: "ownImport" })}</div></div></div>`;
NM.ui.connect = async function () {
    const agent = val("wAgent").replace(/\/+$/, ""), key = val("wKey");
    if (!agent || !key) { NM.toast("Two things are needed", "The server address and the access code"); return; }
    if (!(await NM.save({ agent }))) return;
    if (NM.prefs.agent !== agent) { NM.toast("Server address not accepted", "Only an address at home or on a VPN, for example http://192.168.1.10:30580"); return; }
    if (!(await NM.setKey(key))) return;
    if (document.activeElement) document.activeElement.blur();
    NM.show("dashboard");
    await NM.refresh();
};

/* ---------- laptop checks ---------- */
const KIND = { program: ["Program", "Its process name, for example onedrive"], folder: ["Folder or share", "For example \\\\nas\\media or %USERPROFILE%\\Documents"], task: ["Scheduled task", "Its exact name in Task Scheduler"] };
NM.ownChecks = function () {
    const all = list(pref("laptopChecks", []));
    const rows = all.map((c, i) => `<div class="gr" style="--c:150px minmax(0,1fr) minmax(0,1.4fr) 40px"><span class="lbl">${KIND[c.kind] ? KIND[c.kind][0] : ""}</span><span>${esc(c.title)}</span><span class="mono lbl">${esc(c.value)}</span>${ib("trash", "Remove " + esc(c.title), "", { ui: "checkDrop", arg: String(i) })}</div>`).join("");
    return `<div class="card"><div class="ch"><h2>Add a check</h2><span class="sub">Read every minute, never sent as a notice</span></div>${rows}
<div class="addf"><select id="cKind" class="inp" aria-label="Kind">${Object.keys(KIND).map((k) => `<option value="${k}">${KIND[k][0]}</option>`).join("")}</select><input id="cValue" class="inp" type="text" aria-label="What to check" placeholder="onedrive, \\\\nas\\media, or a task name" spellcheck="false"><input id="cTitle" class="inp" type="text" aria-label="Shown as" placeholder="Shown as">${bt("plus", "Add", "", { ui: "checkAdd" })}</div></div>`;
};
NM.ui.checkAdd = async function () {
    const value = val("cValue"), kind = val("cKind");
    if (!value) { NM.toast("Nothing to check yet", KIND[kind] ? KIND[kind][1] : ""); return; }
    if (await NM.save({ laptopChecks: list(pref("laptopChecks", [])).concat({ kind, value, title: val("cTitle") || value }) })) { document.activeElement.blur(); NM.draw(); NM.toast("Check added", "Its first answer comes within a minute"); }
};
NM.ui.checkDrop = async function (i) { if (await NM.save({ laptopChecks: list(pref("laptopChecks", [])).filter((c, n) => n !== Number(i)) })) NM.draw(); };

/* ---------- own names ---------- */
NM.ownNames = function () {
    const mine = pref("names", {}), keys = Object.keys(mine).sort(), boxes = list(NM.data().containers).map((c) => String(c.name).replace(/^ix-/, "")).sort();
    const rows = keys.map((k) => `<div class="gr" style="--c:minmax(0,1fr) minmax(0,1.2fr) 40px"><span class="mono lbl">${esc(k)}</span><span>${esc(String(mine[k]).split("|")[0].trim())}</span>${ib("trash", "Remove the name of " + esc(k), "", { ui: "nameDrop", arg: k })}</div>`).join("");
    return `<div class="card"><div class="ch"><h2>Your own names</h2><span class="sub">For containers</span></div><div class="own">${rows || empty("None yet. Well known apps already have a readable name.")}</div>
<div class="addf two"><input id="nBox" class="inp" type="text" list="nList" aria-label="Container" placeholder="Container" spellcheck="false"><datalist id="nList">${boxes.map((b) => `<option value="${esc(b)}"></option>`).join("")}</datalist><input id="nTitle" class="inp" type="text" aria-label="Your name for it" placeholder="Your name for it">${bt("plus", "Add", "", { ui: "nameAdd" })}</div></div>`;
};
NM.ui.nameAdd = async function () {
    const k = val("nBox").toLowerCase().replace(/^ix-/, ""), t = val("nTitle");
    if (!k || !t) { NM.toast("Two things are needed", "The container and your name for it"); return; }
    if (await NM.save({ names: Object.assign({}, pref("names", {}), { [k]: t }) })) { document.activeElement.blur(); NM.draw(); }
};
NM.ui.nameDrop = async function (k) { const n = Object.assign({}, pref("names", {})); delete n[k]; if (await NM.save({ names: n })) NM.draw(); };

/* ---------- update folder ---------- */
NM.ownUpdates = () => `<div class="card"><div class="ch"><h2>Updates of this app</h2></div><div class="set"><label for="uFolder">Update folder<small>A folder or share with NAS Monitor Setup files. Only a setup signed by the maker of this copy is started</small></label><input id="uFolder" type="text" value="${esc(pref("updateFolder", ""))}" placeholder="\\\\nas\\software" spellcheck="false"></div><div class="acts2">${bt("check", "Use this folder", "", { ui: "folderSet" })}</div></div>`;
NM.ui.folderSet = async function () {
    const f = val("uFolder").replace(/\\+$/, "");
    if (!(await NM.save({ updateFolder: f }))) return;
    if (document.activeElement) document.activeElement.blur();
    if (pref("updateFolder", "") !== f) { NM.toast("Folder not accepted", "It must start with a drive, C:\\, or be a share, \\\\server\\share"); return; }
    NM.toast(f ? "Update folder saved" : "Update folder removed", "");
    NM.ui.updateLook();
};

/* ---------- one file with the personal settings; never the access code ---------- */
const PART = ["agent", "updateFolder", "names", "laptopChecks", "quietChecks", "ui"];
NM.ownFile = () => `<div class="card"><div class="ch"><h2>Settings file</h2><span class="sub">For another computer</span></div><p class="lbl why2">Names, laptop checks, folders and the look. The access code is never in it.</p><div class="acts2">${bt("dl", "Save a file", "", { ui: "ownExport" })}${bt("ext", "Use a file", "", { ui: "ownImport" })}</div></div>`;
NM.ui.ownExport = async function () {
    const out = { nasMonitorSettings: 1 };
    PART.forEach((k) => { if (NM.prefs[k] != null) out[k] = NM.prefs[k]; });
    try { const r = await NM.call("save_report", { name: "NAS Monitor settings.json", text: JSON.stringify(out, null, 2) }); NM.toast("Settings saved", (r && r.file ? r.file + ", " : "") + "in Downloads"); } catch (e) { NM.toast("Not saved", String(e && e.message ? e.message : e)); }
};
NM.ui.ownImport = function () {
    const i = document.createElement("input");
    i.type = "file"; i.accept = ".json,application/json";
    i.addEventListener("change", async () => {
        const f = i.files && i.files[0];
        if (!f) return;
        if (f.size > 200000) { NM.toast("Not used", "This file is too large"); return; }
        await NM.useFile(await f.text());
    });
    i.click();
};
NM.useFile = async function (text) {
    let o = null;
    try { o = JSON.parse(text); } catch (e) { /* said below */ }
    if (!o || o.nasMonitorSettings !== 1) { NM.toast("Not used", "This is not a settings file of NAS Monitor"); return false; }
    const part = {};
    PART.forEach((k) => { if (o[k] != null) part[k] = o[k]; });
    if (!(await NM.save(part))) return false;
    if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
    NM.draw();
    NM.toast("Settings taken over", Object.keys(NM.prefs.names || {}).length + " names, " + list(NM.prefs.laptopChecks).length + " laptop checks");
    return true;
};
})();
