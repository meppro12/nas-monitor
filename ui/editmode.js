"use strict";
/* Dashboard layout: order, width (1 to 6 columns), height (2 to 9 fine rows), hidden and added cards. Kept in prefs.ui, checked by prefs.rs. */
(function () {
const NM = window.NM, { esc, bt, ib, IC } = NM.kit;
const BASE = ["system", "storage", "network", "services", "activity"], EXTRA = ["issues", "disks", "updates", "snapshots", "top", "internet", "backups", "gpu", "cpu", "memory", "temperature", "apps", "containers", "jobs"];
const NAMES = { system: "System status", storage: "Storage pool", network: "Network", services: "Services", activity: "Activity", issues: "Open issues", disks: "Disks", updates: "Updates", snapshots: "Snapshots", top: "Busiest containers", internet: "Internet", backups: "Backups", gpu: "GPU", cpu: "CPU", memory: "Memory", temperature: "Temperature", apps: "Apps", containers: "Containers", jobs: "Jobs" };
const DW = { services: 4, cpu: 1, memory: 1, temperature: 1, containers: 1 }, DH = { services: 6, activity: 6, gpu: 2, cpu: 2, memory: 2, temperature: 2, containers: 2, apps: 4 };
const PRESET = {
    overview: { cards: BASE, spans: { system: 2, storage: 2, network: 2, services: 4, activity: 2 }, rows: {}, hidden: [], added: [] },
    focus: { cards: ["services", "activity", "system", "storage", "network"], spans: { services: 4, activity: 2, system: 6 }, rows: { services: 9, activity: 9, system: 3 }, hidden: ["storage", "network"], added: [] },
    compact: { cards: ["system", "storage", "issues", "services", "activity", "network"], spans: { system: 2, storage: 2, issues: 2, services: 6 }, rows: { services: 3 }, hidden: ["activity", "network"], added: ["issues"] },
};
const DENS = { compact: { unit: 79, gap: 8, pad: 22, svc: 33 }, comfortable: { unit: 82, gap: 12, pad: 26, svc: 36 }, spacious: { unit: 87, gap: 18, pad: 42, svc: 44 } };
const arr = (v) => (Array.isArray(v) ? v : []), obj = (v) => (v && typeof v === "object" ? v : {}), size = (v, d, lo, hi) => (v >= lo && v <= hi ? Math.round(v) : d);
let draft = null;
const saved = () => { const u = obj((NM.prefs || {}).ui); return { cards: arr(u.cards), spans: obj(u.spans), rows: obj(u.rows), hidden: arr(u.hidden), added: arr(u.added), layout: u.layout || "overview" }; };
const now = () => draft || saved();
function shown(u) {
    const all = u.cards.filter((c) => NAMES[c]);
    BASE.concat(u.added).forEach((c) => { if (NAMES[c] && !all.includes(c)) all.push(c); });
    return all.filter((c) => !u.hidden.includes(c) && (BASE.includes(c) || u.added.includes(c)));
}
NM.layout = function () {
    const u = now(), d = DENS[obj((NM.prefs || {}).ui).density] || DENS.comfortable;
    const w = (id) => size(u.spans[id], DW[id] || 2, 1, 6), h = (id) => size(u.rows[id], DH[id] || 3, 2, 9);
    return { order: shown(u), w, h, svc: d.svc, px: (id) => d.unit * h(id) + d.gap * (h(id) - 1) - d.pad };
};

/* ---------- edit mode ---------- */
const copy = (u) => ({ cards: u.cards.slice(), spans: Object.assign({}, u.spans), rows: Object.assign({}, u.rows), hidden: u.hidden.slice(), added: u.added.slice(), layout: u.layout });
const mark = () => { draft.layout = "custom"; };
const tools = {
    bar() {
        const on = shown(draft), off = BASE.concat(EXTRA).filter((c) => !on.includes(c));
        return `<div class="banner"><b>Edit layout</b><span class="lbl">Drag to move, pick a size or drag the corner</span><span class="sp"></span><div class="seg" role="group" aria-label="Ready layouts">${[["overview", "Overview"], ["focus", "Focus"], ["compact", "Compact"]].map((p) => `<button type="button" class="${draft.layout === p[0] ? "on" : ""}" aria-pressed="${draft.layout === p[0]}" data-ui="layoutPreset" data-arg="${p[0]}">${p[1]}</button>`).join("")}</div>${bt("x", "Cancel", "", { ui: "layoutCancel" })}${bt("check", "Save layout", "pri", { ui: "layoutSave" })}</div>
${NM.gallery.list(off, NAMES)}`;
    },
    tools(id, title) {
        const L = NM.layout();
        return `<div class="epill"><button type="button" class="gp" data-grip="${id}" title="Drag, or use the arrow keys" aria-label="Move ${esc(title)}"><svg viewBox="0 0 24 24">${IC.grip}</svg></button>${NM.gallery.sizes(id, L.w(id), L.h(id))}${ib("x", "Hide " + title, "", { ui: "cardHide", arg: id })}</div><button type="button" class="rz" data-size="${id}" title="Drag to resize, or use the arrow keys" aria-label="Resize ${esc(title)}, now ${L.w(id)} wide and ${L.h(id)} high"><svg viewBox="0 0 14 14"><path d="M12 5 5 12M12 9l-3 3"/></svg></button>`;
    },
};
const start = () => { draft = copy(saved()); draft.cards = shown(draft).concat(draft.cards.filter((c) => !shown(draft).includes(c))); NM.editing = tools; };
const stop = () => { draft = null; drag = null; NM.editing = null; NM.dragging = null; tag(); };
NM.ui.editLayout = function () { NM.ui.close(); start(); NM.show("dashboard"); };
NM.ui.layoutCancel = function () { stop(); NM.draw(); };
NM.ui.layoutPreset = function (p) { draft = Object.assign(copy(Object.assign({ layout: p }, PRESET[p])), { layout: p }); NM.draw(); };
NM.ui.layoutSave = async function () {
    const part = Object.assign(copy(draft), { grid: 6 });
    if (!(await NM.save({ ui: part }))) return;
    stop();
    NM.draw();
    NM.toast("Layout saved", "");
};
NM.ui.cardHide = function (c) { if (BASE.includes(c)) draft.hidden = draft.hidden.filter((x) => x !== c).concat(c); else draft.added = draft.added.filter((x) => x !== c); mark(); NM.draw(); };
NM.ui.cardAdd = function (c) {
    draft.hidden = draft.hidden.filter((x) => x !== c);
    if (EXTRA.includes(c) && !draft.added.includes(c)) draft.added.push(c);
    draft.cards = shown(draft).filter((x) => x !== c).concat(c, draft.cards.filter((x) => x !== c && !shown(draft).includes(x)));
    mark(); NM.draw();
};
function place(id, target) {
    const o = shown(draft), from = o.indexOf(id), to = o.indexOf(target);
    if (from < 0 || to < 0 || from === to) return;
    o.splice(from, 1);
    o.splice(to, 0, id);
    draft.cards = o.concat(draft.cards.filter((x) => !o.includes(x)));
    mark(); NM.draw();
}
function resize(id, w, h) {
    const L = NM.layout(), nw = Math.min(6, Math.max(1, w)), nh = Math.min(9, Math.max(2, h));
    if (L.w(id) === nw && L.h(id) === nh) return;
    draft.spans[id] = nw; draft.rows[id] = nh;
    mark(); NM.draw();
}

NM.ui.cardSize = function (arg) { const [id, k] = arg.split(":"), s = NM.gallery.size(k); if (s) resize(id, s[0], s[1]); };

/* ---------- mouse, pen and touch ---------- */
let drag = null, over = null, label = null;
function tag(text, e) {
    if (!text) { if (label) label.remove(); label = null; return; }
    if (!label) { label = document.createElement("div"); label.className = "dragtag"; document.body.appendChild(label); }
    const z = Number(getComputedStyle(document.documentElement).getPropertyValue("--z")) || 1;
    label.textContent = text;
    label.style.left = (e.clientX + 14) / z + "px"; label.style.top = (e.clientY + 14) / z + "px";
}
const cardOf = (id) => document.querySelector(`.board>[data-card="${id}"]`);
document.addEventListener("pointerdown", (e) => {
    if (!NM.editing || e.button !== 0 || !e.target.closest) return;
    const c = e.target.closest(".board>[data-card]");
    if (!c || e.target.closest("[data-ui]")) return;
    e.preventDefault();
    const z = e.target.closest("[data-size]");
    drag = { id: c.dataset.card, size: !!z };
    over = drag.id;
    const f = e.target.closest("button"); if (f) f.focus();
    if (!z) { NM.dragging = drag.id; NM.draw(); }
});
document.addEventListener("pointermove", (e) => {
    if (!drag || !NM.editing) return;
    const card = cardOf(drag.id);
    if (!card) return;
    const gliding = (el) => (el.getAnimations ? el.getAnimations() : []);
    if (drag.size) {
        gliding(card).forEach((a) => a.finish());
        const g = card.parentElement, s = getComputedStyle(g), cols = s.gridTemplateColumns.split(" ").length, r = card.getBoundingClientRect(), gr = g.getBoundingClientRect();
        const step = (gr.width + parseFloat(s.columnGap)) / cols, unit = r.height / NM.layout().h(drag.id);
        const w = Math.round((e.clientX - r.left) / step), h = Math.round((e.clientY - r.top) / unit);
        resize(drag.id, cols < 6 && w >= cols ? Math.max(NM.layout().w(drag.id), cols) : w, h);
        tag(NM.layout().w(drag.id) + " x " + NM.layout().h(drag.id), e);
        return;
    }
    tag(NAMES[drag.id], e);
    const hit = document.elementFromPoint(e.clientX, e.clientY), t = hit && hit.closest && hit.closest(".board>[data-card]"), id = t && !gliding(t).length ? t.dataset.card : null;
    /* a card is passed once: it must be left before it can be passed again, so cards never flicker */
    if (id && id !== over) { over = id; if (id !== drag.id) place(drag.id, id); }
});
const end = () => { if (!drag) return; drag = null; over = null; NM.dragging = null; tag(); NM.draw(); };
document.addEventListener("pointerup", end);
document.addEventListener("pointercancel", end);

/* ---------- keyboard ---------- */
document.addEventListener("keydown", (e) => {
    if (!NM.editing) return;
    if (e.key === "Escape") { NM.ui.layoutCancel(); return; }
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key], g = e.target.dataset && e.target.dataset.grip, z = e.target.dataset && e.target.dataset.size;
    if (!step || !(g || z)) return;
    e.preventDefault();
    if (z) resize(z, NM.layout().w(z) + step[0], NM.layout().h(z) + step[1]);
    else { const o = shown(draft), t = o[o.indexOf(g) + step[0] + step[1]]; if (t) place(g, t); }
    const b = document.querySelector(z ? `[data-size="${z}"]` : `[data-grip="${g}"]`); if (b) b.focus();
});
})();
