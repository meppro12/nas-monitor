"use strict";
/* Motion: only when something really changed, short, and never in the way of a reading.
   Its own switch in Customize, Motion. Card moved or resized: glides to its place. Bar: grows to its new length. Off with Reduced. */
(function () {
const NM = window.NM;
const ease = "cubic-bezier(.2,.8,.2,1)";
const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
const on = () => document.documentElement.dataset.motion !== "reduced" && !(document.documentElement.dataset.motion === "system" && calm.matches) && !document.hidden && typeof document.body.animate === "function";
/* every service icon stays in memory, so a page never shows empty tiles while it loads them */
const keep = [];
((window.NM_NAMES || {}).rows || []).forEach((r) => { if (/^[a-z0-9-]+$/.test(String(r[3] || ""))) { const i = new Image(); i.src = "icons/" + r[3] + ".png"; if (i.decode) i.decode().catch(() => {}); keep.push(i); } });

const draw = NM.draw, show = NM.show;
const places = () => { const m = new Map(); document.querySelectorAll(".board>[data-card]").forEach((e) => m.set(e.dataset.card, e.getBoundingClientRect())); return m; };
NM.draw = function () {
    const glide = NM.editing && NM.current === "dashboard" && on(), before = glide ? places() : null;
    draw();
    if (!glide) return;
    document.querySelectorAll(".board>[data-card]").forEach((e) => {
        const a = before.get(e.dataset.card), b = e.getBoundingClientRect();
        if (!a) { e.animate([{ opacity: 0, transform: "scale(.96)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: ease }); return; }
        const x = a.left - b.left, y = a.top - b.top, w = a.width / b.width, h = a.height / b.height;
        if (Math.abs(x) + Math.abs(y) < 2 && Math.abs(w - 1) + Math.abs(h - 1) < .01) return;
        e.getAnimations().forEach((q) => q.cancel());
        const z = Number(getComputedStyle(document.documentElement).getPropertyValue("--z")) || 1;
        e.animate([{ transformOrigin: "0 0", transform: `translate(${x / z}px,${y / z}px)` }, { transformOrigin: "0 0", transform: "none" }], { duration: 220, easing: ease });
    });
};
/* a page enters once; a refresh of the readings never starts it again */
let timer = 0;
function enter() {
    const m = document.getElementById("main");
    if (!m || !on()) return;
    clearTimeout(timer);
    m.classList.add("enter");
    timer = setTimeout(() => m.classList.remove("enter"), 600);
}
NM.show = function (name) {
    enter();
    show(name);
};
/* another window is in front: the current in the electrical line rests */
const rest = () => document.documentElement.classList.toggle("rest", document.hidden || !document.hasFocus());
["focus", "blur"].forEach((n) => window.addEventListener(n, rest));
document.addEventListener("visibilitychange", rest);
enter();
const toast = NM.toast;
NM.toast = function (a, b) {
    toast(a, b);
    const t = document.getElementById("toasts").lastElementChild;
    if (t && on()) t.animate([{ opacity: 0, transform: "translateX(16px)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: ease });
};
NM.motionOn = on;
})();
