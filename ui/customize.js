"use strict";
/* Look of the window: theme, accent, layout. Kept in prefs.ui, checked by prefs.rs. Also the search and the app icons. */
(function () {
const NM = window.NM, { esc, bt, ib, list, ico, cr, TH, known } = NM.kit;
const root = document.documentElement, layer = () => document.getElementById("layer");
const DEF = { mode: "system", darkTheme: "graphite", lightTheme: "daylight", accent: "copper", accentCustom: "", density: "comfortable", radius: "soft", cardStyle: "outline", background: "solid", fontScale: 100, motion: "system", sidebar: "full", hidden: [], added: [], rows: {}, spans: {}, cards: [], layout: "overview", startPage: "last", lastPage: "dashboard", sideWidth: 232 };
const PAGES = [["dashboard", "Dashboard"], ["issues", "Issues"], ["performance", "Performance"], ["storage", "Storage"], ["backups", "Backups"], ["containers", "Containers"], ["network", "Network"], ["jobs", "Jobs"], ["cleanup", "Clean up"], ["updates", "Updates"], ["laptop", "Laptop"], ["log", "Log"], ["settings", "Settings"]];
const media = window.matchMedia("(prefers-color-scheme: dark)");
/* a small window starts with icons; opening the menu there holds until the window grows again */
const narrow = window.matchMedia("(max-width:1180px)");
let wide = false;
const size = (w) => Math.min(340, Math.max(180, Math.round(Number(w) || 232)));
const get = () => Object.assign({}, DEF, (NM.prefs && NM.prefs.ui) || {});
const isDark = (u) => u.mode === "dark" || (u.mode === "system" && media.matches);

NM.look = function () {
    const u = get(), dark = isDark(u), d = root.dataset;
    const look = dark ? u.darkTheme : u.lightTheme;
    if (d.look && d.look !== look && NM.motionOn && NM.motionOn()) { root.classList.add("theming"); setTimeout(() => root.classList.remove("theming"), 260); }
    d.look = look;
    d.tone = dark ? "dark" : "light";
    d.accent = u.accent; d.density = u.density; d.radius = u.radius; d.cards = u.cardStyle; d.motion = u.motion; d.side = narrow.matches ? (wide ? "full" : "icons") : u.sidebar;
    root.style.setProperty("--side", (d.side === "icons" ? 64 : size(u.sideWidth)) + "px");
    if (window.NM.line) window.NM.line(d.side === "icons");
    d.hide = (Array.isArray(u.hidden) ? u.hidden : []).join(" ");
    root.style.setProperty("--z", String((Number(u.fontScale) || 100) / 100));
    if (u.accent === "custom" && u.accentCustom) root.style.setProperty("--accent", u.accentCustom); else root.style.removeProperty("--accent");
    document.body.classList.toggle("glass", u.background === "gradient");
};
media.addEventListener("change", () => NM.look());
narrow.addEventListener("change", () => { wide = false; NM.draw(); });

/* the look is applied, and the start page opened, as soon as the saved settings are read */
let opened = false;
const draw = NM.draw, show = NM.show;
NM.draw = function () {
    if (!opened && NM.prefs && NM.prefs.ui) {
        opened = true;
        const u = NM.isPanel ? { startPage: "panel" } : get(), want = u.startPage === "last" ? u.lastPage : u.startPage, page = want === "lost" ? "cleanup" : want;
        if (NM.pages[page]) NM.current = page;
    }
    NM.look();
    draw();
    icons();
};
NM.show = function (name) {
    show(name);
    if (opened && NM.prefs.ui && NM.prefs.ui.lastPage !== NM.current) NM.save({ ui: { lastPage: NM.current } });
};

/* ---------- customize panel ---------- */
const seg = (key, now, opts) => `<div class="seg" role="group">${opts.map((o) => `<button type="button" class="${String(now) === String(o[0]) ? "on" : ""}" aria-pressed="${String(now) === String(o[0])}" data-ui="setLook" data-arg="${key}:${o[0]}">${o[1]}</button>`).join("")}</div>`;
const field = (label, body, note) => `<div><div class="fl">${label}</div>${body}${note ? `<div class="lbl" style="margin-top:4px">${note}</div>` : ""}</div>`;
const theme = (key, now, id, name, t) => `<button type="button" class="thx ${now === id ? "on" : ""}" aria-pressed="${now === id}" data-ui="setLook" data-arg="${key}:${id}"><span class="thp" style="background:${t[0]};border-color:${t[2]}"><i style="background:${t[1]};width:70%"></i><i style="background:${t[3]};width:40%"></i></span><span>${name}</span></button>`;
NM.ui.customize = function () {
    const u = get(), hidden = Array.isArray(u.hidden) ? u.hidden : [];
    layer().innerHTML = `<div class="scrim" data-ui="close"></div><aside class="panel" aria-label="Customize"><div class="ph"><h2>Customize</h2><span class="lbl">Changes apply at once</span>${ib("x", "Close", "", { ui: "close" })}</div>
<div class="pcols"><div class="pcol"><div class="pch">Theme</div>
${field("Mode", seg("mode", u.mode, [["system", "System"], ["light", "Light"], ["dark", "Dark"]]), u.mode === "system" ? "Follows Windows, now " + (media.matches ? "dark" : "light") : "")}
${field("Dark theme", `<div class="ths">${theme("darkTheme", u.darkTheme, "graphite", "Graphite", TH.g)}${theme("darkTheme", u.darkTheme, "midnight", "Midnight", TH.m)}${theme("darkTheme", u.darkTheme, "contrast", "High contrast", TH.h)}${theme("darkTheme", u.darkTheme, "ocean", "Ocean", TH.o)}${theme("darkTheme", u.darkTheme, "forest", "Forest", TH.f)}</div>`)}
${field("Light theme", `<div class="ths">${theme("lightTheme", u.lightTheme, "daylight", "Daylight", TH.d)}${theme("lightTheme", u.lightTheme, "mist", "Mist", TH.s)}${theme("lightTheme", u.lightTheme, "sand", "Sand", TH.n)}</div>`)}
${field("Accent", `<div class="acc">${["copper", "violet", "blue", "teal", "green", "orange", "rose", "neutral"].map((a) => `<button type="button" class="ac-${a} ${u.accent === a ? "on" : ""}" title="${a === "copper" ? "theme colour" : a}" aria-label="Accent ${a === "copper" ? "theme colour" : a}" aria-pressed="${u.accent === a}" data-ui="setLook" data-arg="accent:${a}"></button>`).join("")}<label class="cu ${u.accent === "custom" ? "on" : ""}">Custom<input type="color" id="czAccent" value="${esc(u.accentCustom || TH.g[3])}"></label></div>`)}
${field("Text size", seg("fontScale", u.fontScale, [[90, "90 %"], [100, "100 %"], [110, "110 %"], [120, "120 %"]]))}</div>
<div class="pcol"><div class="pch">Layout</div>
${field("Background", seg("background", u.background, [["solid", "Solid"], ["gradient", "Gradient"]]))}
${field("Card style", seg("cardStyle", u.cardStyle, [["outline", "Outline"], ["raised", "Raised"], ["flat", "Flat"]]))}
${field("Corners", seg("radius", u.radius, [["sharp", "Sharp"], ["soft", "Soft"], ["round", "Round"]]))}
${field("Density", seg("density", u.density, [["compact", "Compact"], ["comfortable", "Comfortable"], ["spacious", "Spacious"]]))}
${field("Menu", seg("sidebar", u.sidebar, [["full", "Full"], ["icons", "Icons only"]]))}
${field("Motion", seg("motion", u.motion, [["system", "Windows"], ["full", "On"], ["reduced", "Off"]]))}
${field("Dashboard", bt("grid", "Edit layout: move, resize, add", "", { ui: "editLayout" }))}
${field("Dashboard cards", `<div class="chips">${[["system", "System"], ["storage", "Storage"], ["network", "Network"], ["services", "Services"], ["activity", "Activity"]].map((c) => `<button type="button" class="chip ${hidden.includes(c[0]) ? "" : "on"}" aria-pressed="${!hidden.includes(c[0])}" data-ui="toggleCard" data-arg="${c[0]}">${c[1]}</button>`).join("")}</div>`)}
${field("Open the app on", seg("startPage", ["last", "dashboard", "issues"].includes(u.startPage) ? u.startPage : "last", [["last", "Last page"], ["dashboard", "Dashboard"], ["issues", "Issues"]]))}</div></div>
<div class="pf">${bt("restart", "Reset all", "", { ui: "resetLook" })}<span class="sp"></span>${bt("check", "Done", "pri", { ui: "close" })}</div></aside>`;
};
async function change(part, quiet) {
    NM.prefs = Object.assign({}, NM.prefs, { ui: Object.assign({}, get(), part) });
    NM.look();
    if (!quiet || document.querySelector("#layer .panel")) NM.ui.customize();
    await NM.save({ ui: part });
    NM.draw();
}
NM.ui.setLook = function (arg) {
    const i = arg.indexOf(":"), key = arg.slice(0, i), v = arg.slice(i + 1);
    return change({ [key]: key === "fontScale" ? Number(v) : v });
};
NM.ui.toggleMenu = function () {
    if (narrow.matches) { wide = !wide; NM.draw(); return; }
    return change({ sidebar: get().sidebar === "icons" ? "full" : "icons" }, true);
};
/* ---------- the line between menu and page ---------- */
(function () {
    const app = document.querySelector(".app");
    if (!app) return;
    const line = document.createElement("div");
    line.id = "split"; line.tabIndex = 0;
    line.setAttribute("role", "separator"); line.setAttribute("aria-orientation", "vertical"); line.setAttribute("aria-controls", "side");
    app.appendChild(line);
    NM.line = (small) => { const t = small ? "Click to open the menu" : "Click to shrink the menu, drag to change its width"; if (line.title !== t) { line.title = t; line.setAttribute("aria-label", t); } line.setAttribute("aria-valuenow", small ? "64" : String(size(get().sideWidth))); };
    let from = null, moved = false, w = 0;
    const zoom = () => Number(getComputedStyle(root).getPropertyValue("--z")) || 1;
    line.addEventListener("pointerdown", (e) => { if (e.button) return; e.preventDefault(); from = e.clientX; moved = false; line.setPointerCapture(e.pointerId); });
    line.addEventListener("pointermove", (e) => {
        if (from == null || (!moved && Math.abs(e.clientX - from) < 4)) return;
        moved = true;
        root.classList.add("sizing");
        w = (e.clientX - app.getBoundingClientRect().left) / zoom();
        /* dragged far to the left it becomes the icon menu */
        const small = w < 130;
        root.dataset.side = small ? "icons" : "full";
        root.style.setProperty("--side", (small ? 64 : size(w)) + "px");
    });
    const end = (e) => {
        if (from == null) return;
        from = null;
        root.classList.remove("sizing");
        if (e.type === "pointercancel") { NM.look(); return; }
        if (!moved) { NM.ui.toggleMenu(); return; }
        const small = w < 130;
        if (narrow.matches) wide = !small;
        const part = small ? {} : { sideWidth: size(w) };
        if (!narrow.matches) part.sidebar = small ? "icons" : "full";
        change(part, true);
    };
    line.addEventListener("pointerup", end);
    line.addEventListener("pointercancel", end);
    line.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") { e.preventDefault(); NM.ui.toggleMenu(); }
        const d = { ArrowLeft: -16, ArrowRight: 16 }[e.key];
        if (d && root.dataset.side !== "icons") { e.preventDefault(); change({ sideWidth: size(size(get().sideWidth) + d) }, true); }
    });
})();
NM.ui.toggleCard = function (c) {
    const h = get().hidden || [];
    return change({ hidden: h.includes(c) ? h.filter((x) => x !== c) : h.concat(c) });
};
NM.ui.resetLook = function () { const keep = Object.assign({}, DEF); delete keep.lastPage; return change(keep); };
document.addEventListener("change", (e) => {
    if (e.target.id !== "czAccent") return;
    const u = get(), names = { graphite: "g", midnight: "m", contrast: "h", daylight: "d", mist: "s", ocean: "o", forest: "f", sand: "n" }, card = TH[names[isDark(u) ? u.darkTheme : u.lightTheme]][1], ratio = Number(cr(e.target.value, card));
    if (ratio < 3) { NM.toast("Accent not used", "Contrast " + ratio + " to 1 is too low, 3 to 1 is needed"); return; }
    change({ accent: "custom", accentCustom: e.target.value });
});

/* ---------- search, Ctrl K ---------- */
const results = (q) => {
    const t = q.trim().toLowerCase(), hit = (s) => String(s || "").toLowerCase().includes(t);
    const rows = PAGES.filter((p) => hit(p[1])).map((p) => ["page:" + p[0], p[1], "Page"]).concat(t ? list(NM.commands.map((c) => ({ c }))).filter((x) => hit(x.c[1])).map((x) => ["run:" + x.c[0], x.c[1], x.c[2]]) : []).concat(t ? list(NM.data().containers).filter((c) => hit(c.name) || hit(known(c.name).title)).slice(0, 12).map((c) => ["box:" + c.name, known(c.name).title, c.name]) : []);
    return rows.map((r) => `<button type="button" class="fi" data-ui="goTo" data-arg="${esc(r[0])}"><span>${esc(r[1])}</span><span class="lbl">${r[2]}</span></button>`).join("") || '<div class="lbl" style="padding:10px 12px">Nothing found</div>';
};
NM.ui.find = function () {
    layer().innerHTML = `<div class="scrim" data-ui="close"></div><div class="modal find" role="dialog" aria-label="Search"><label class="search">${ico("search")}<input id="fq" type="text" placeholder="Search pages, containers and commands" autocomplete="off" aria-label="Search pages and containers"></label><div id="fr">${results("")}</div></div>`;
    document.getElementById("fq").focus();
};
NM.ui.goTo = function (arg) {
    const i = arg.indexOf(":"), kind = arg.slice(0, i), name = arg.slice(i + 1);
    NM.ui.close();
    if (kind === "run") { NM.ui[name](); return; }
    NM.show(kind === "page" ? name : "containers");
    if (kind === "box") NM.ui.detail(name);
};
document.addEventListener("input", (e) => { if (e.target.id === "fq") document.getElementById("fr").innerHTML = results(e.target.value); });
document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); NM.ui.find(); }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") { e.preventDefault(); NM.ui.toggleMenu(); }
    if (e.key === "Enter" && e.target.id === "fq") { const b = document.querySelector("#fr .fi"); if (b) NM.ui.goTo(b.dataset.arg); }
});

/* ---------- app icons kept by the agent, for services without an icon in the app ---------- */
const found = {};
function icons() {
    const T = window.__TAURI__, invoke = T && T.core && T.core.invoke;
    if (!invoke || !NM.connected()) return;
    document.querySelectorAll(".sic.let[data-icon]").forEach((el) => {
        const n = el.dataset.icon;
        const put = (src) => { if (typeof src !== "string" || !src.startsWith("data:image/")) return; const i = document.createElement("img"); i.src = src; i.alt = ""; el.className = "sic img"; el.removeAttribute("data-icon"); el.replaceChildren(i); };
        if (n in found) { put(found[n]); return; }
        found[n] = null;
        Promise.resolve(invoke("app_icon", { name: n })).then((src) => {
            found[n] = src || null;
            if (src) document.querySelectorAll(".sic.let[data-icon]").forEach((x) => { if (x.dataset.icon === n) { const i = document.createElement("img"); i.src = src; i.alt = ""; if (!String(src).startsWith("data:image/")) return; x.className = "sic img"; x.removeAttribute("data-icon"); x.replaceChildren(i); } });
        }, () => {});
    });
}
})();
