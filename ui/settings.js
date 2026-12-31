"use strict";
(function () {
const { esc, bt } = window.NM.kit;
window.NM.page("settings", function () {
    const p = window.NM.prefs || {};
    const field = (id, title, note, type, value, more) => `<label for="${id}">${title}<small>${note}</small></label><input id="${id}" type="${type}" ${type === "checkbox" ? (value ? "checked" : "") : `value="${esc(value)}"`} ${more || ""}>`;
    return `<div class="toolbar"><h1>Settings</h1><span class="sp"></span>${bt("check", "Save", "pri", { ui: "saveSettings" })}</div>
<div class="cols2 setg"><div class="colv"><div class="card"><div class="ch"><h2>Server</h2></div><div class="set">${field("sAgent", "Server address", "NAS Agent on the server", "text", p.agent, 'placeholder="http://192.168.1.10:30580"')}${field("sKey", "Access code", "Kept in Windows Credential Manager", "password", "", 'placeholder="Leave empty to keep the saved code" autocomplete="off"')}${field("sPoll", "Read every", "Minutes between two readings", "number", p.pollMinutes, 'min="1"')}</div></div><div class="card"><div class="ch"><h2>Window and tray icon</h2></div><div class="set">${field("sAuto", "Start with Windows", "Quietly, beside the clock", "checkbox", window.NM.autostart)}${field("sTray", "Close button hides it", "Off: the close button ends the app", "checkbox", p.closeToTray)}${field("sMin", "Minimize hides it too", "Off: it stays on the taskbar", "checkbox", p.minToTray)}${field("sClick", "Click on the icon opens the quick view", "Off: it opens this window. Two clicks always do", "checkbox", p.trayClick !== "window")}</div></div>${window.NM.limitsCard()}${window.NM.about()}${window.NM.ownUpdates()}</div><div class="colv"><div class="card"><div class="ch"><h2>Notices</h2></div><div class="set">${field("sNotif", "Windows notices", "Only for faults that stay open", "checkbox", p.notifications)}${field("sAfter", "Wait before a notice", "Minutes", "number", p.noticeAfterMin, 'min="2" max="60"')}${field("sRepeat", "Remind again", "Hours", "number", p.repeatHours, 'min="0"')}${field("sSum", "Daily summary", "Time of day", "time", p.summaryAt)}${field("sSumOn", "Send the daily summary", "Only when a problem is still open", "checkbox", p.noticeSummary !== false)}${field("sFixed", "Tell me when it is fixed", "Follows a notice that was sent", "checkbox", p.noticeFixed !== false)}${field("sSound", "Sound", "Off: the notice comes without a sound", "checkbox", p.noticeSound !== false)}${field("sQuiet", "Quiet hours", "A problem waits until they end", "checkbox", p.quietOn)}${field("sFrom", "Quiet from", "Time of day", "time", p.quietFrom || "22:00")}${field("sTo", "Quiet until", "Time of day", "time", p.quietTo || "07:00")}</div></div>${window.NM.ownNames()}${window.NM.ownFile()}</div></div>`;
});
window.NM.ui.saveSettings = async function () {
    const NM = window.NM, g = (id) => document.getElementById(id), key = g("sKey").value;
    const a = await NM.save({ agent: g("sAgent").value.trim(), pollMinutes: Number(g("sPoll").value), notifications: g("sNotif").checked, noticeAfterMin: Number(g("sAfter").value), repeatHours: Number(g("sRepeat").value), summaryAt: g("sSum").value, closeToTray: g("sTray").checked, minToTray: g("sMin").checked, trayClick: g("sClick").checked ? "panel" : "window", noticeSummary: g("sSumOn").checked, noticeFixed: g("sFixed").checked, noticeSound: g("sSound").checked, quietOn: g("sQuiet").checked, quietFrom: g("sFrom").value, quietTo: g("sTo").value });
    await NM.setAutostart(g("sAuto").checked);
    let b = await NM.saveLimits();
    /* an address outside the home network or the VPN is refused: say so, never "Saved" */
    const want = g("sAgent") ? g("sAgent").value.trim().replace(/\/+$/, "") : "";
    if (a && want && NM.prefs.agent !== want) { NM.toast("Server address not accepted", "Only an address at home or on the VPN, for example http://192.168.1.10:30580"); g("sAgent").value = NM.prefs.agent; return; }
    if (key) { b = (await NM.setKey(key)) && b; if (g("sKey")) g("sKey").value = ""; }
    if (a && b) NM.toast("Saved", "");
};
})();
