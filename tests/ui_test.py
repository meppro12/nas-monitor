"""Window test ( test data, headless Chrome, the app's own security policy).
Every page draws in three server states without a script error, confirmed actions need a second click,
hostile names are shown as text, nothing spills over the window.
Run: python3 tests/ui_test.py   (prints RESULT n OK, m FAIL)"""
import asyncio, json, os, pathlib, sys
from playwright.async_api import async_playwright

ROOT = pathlib.Path(__file__).resolve().parent.parent
CONF = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text())
UI = (ROOT / "src-tauri" / CONF["build"]["frontendDist"]).resolve()
CSP = CONF["app"]["security"]["csp"]
TYPES = {".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png"}
MOCK = r"""
(() => {
const G = 2 ** 30, M = 2 ** 20, now = Math.floor(Date.now() / 1000), EVIL = '<img src=x onerror="window.HACKED=1">';
const hist = Array.from({ length: 60 }, (_, i) => ({ t: now - (59 - i) * 60, cpu: 20 + i % 9, mem: 60, rx: M + i * 1e4, tx: 1e5, dr: M, dw: M, temp: 30 + i % 3, gpu: i % 5 }));
const box = (name, x) => Object.assign({ name, image: 'repo/' + name.length + ':1', state: 'running', status: 'Up 2 days', health: 'healthy', cpu: 1.5, mem: 300 * M, ports: ['8080'], project: 'demo', restarts: 0, started: '2026-12-20T10:00:00Z' }, x);
const data = () => ({ system: { hostname: 'test-nas', version: '25.04', uptime_s: 93600 },
  resources: { live: { cpu: 21, load: [2, 1, 1], mem: { total: 24 * G, used: 15 * G, arc: 5 * G }, net: { rx: 5e5, tx: 5e4 }, disk: { read: M, write: M }, temp: 28, gpu: null }, history: hist },
  storage: { snapshot_total: 14, pools: [{ name: 'pool-a', size: 900 * G, alloc: 600 * G, free: 300 * G, cap: 69, health: 'ONLINE', scan: { running: false, errors: 0, finished: now - 9e5 } }, { name: 'boot-pool', size: 220 * G, alloc: 3 * G, free: 217 * G, cap: 1, health: 'ONLINE' }],
    datasets: [{ name: 'pool-a/' + EVIL, used: 400 * G, snapshots: { count: 3, newest: now } }], disks: [{ name: 'sda', size: 900 * G, model: 'M1', kind: 'HDD', pool: 'pool-a', smart: 'passed', temp: 26, power_on_hours: 10, reallocated: 0 }, { name: 'sdb', size: 900 * G, smart: 'standby' }] },
  containers: [box('web-one'), box('web-two', { state: 'exited', health: null, cpu: null, mem: null, ports: [] }), box(EVIL), ...Array.from({ length: 60 }, (_, i) => box('a-long-container-name-number-' + i))],
  jobs: { cron: [{ id: 3, description: 'Check', enabled: true, schedule: '*/15 * * * *' }], snapshot_tasks: [], scrub_tasks: [], watchdog: { backup: { time: 'today', ok: true, text: 'fine' } }, night_jobs: {} },
  activity: [{ time: '2026-12-22 11:30', text: EVIL, source: 'Log' }] });
const view = () => window.__MODE === 'down' ? { at: 1, agent: { status: 'down', error: 'No answer' }, issues: null, jobs: null, laptop: null }
  : window.__MODE === 'part' ? { at: 1, agent: { status: 'ok', data: { storage: { error: 'x' }, containers: { error: 'x' }, jobs: { cron: { error: 'x' } } } }, issues: [], jobs: null, laptop: null }
  : { at: 1, agent: { status: 'ok', data: data() }, issues: [{ level: 'fail', title: EVIL, cause: 'Exit code 1', source: 'Docker', since: now - 60, actions: [{ action: 'container.start', target: 'web-two', label: 'Start web-two' }], commands: [{ label: 'Log', cmd: 'sudo docker logs web-two' }] }], jobs: [{ id: 3, runnable: true }], laptop: [{ title: 'Share', level: 'ok', detail: 'Reachable' }] };
const views = { apps: { truenas: [{ name: 'app', state: 'RUNNING', version: '1.0', upgrade: true }] }, history: { alerts: [] }, lostspace: { df: [{ type: 'Images', count: 3, size: 5e9, reclaimable: 2e9 }], commands: [] }, logtail: { ok: true, text: 'line ' + EVIL } };
window.__calls = [];
window.__TAURI__ = { core: { invoke: async (cmd, a) => { window.__calls.push([cmd, a]); if (cmd === 'view' || cmd === 'refresh') return view(); if (cmd === 'load_prefs' || cmd === 'save_prefs') return { agent: 'http://192.168.1.10:30580', pollMinutes: 1 }; if (cmd === 'read_view') return views[a.name]; if (cmd === 'action') return { ok: true, text: 'finished' }; if (cmd === 'update_check') return { current: '4.5.1', newer: window.__NEWER || null }; if (cmd === 'update_start') { if (window.__BAD) throw 'The setup is not signed by the maker.'; return null; } return null; } },
  event: { listen: async () => () => {} }, window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) } };
})();
"""
PAGES = ["dashboard", "issues", "storage", "containers", "network", "jobs", "cleanup", "updates", "laptop", "log", "settings"]
ok = fail = 0


def check(cond, name):
    global ok, fail
    if cond:
        ok += 1; print("  OK   " + name)
    else:
        fail += 1; print("  FAIL " + name)


async def serve(route):
    f = (UI / route.request.url.split("app.test/", 1)[1].split("?")[0]).resolve()
    if f.is_file() and f.is_relative_to(UI):
        await route.fulfill(status=200, body=f.read_bytes(), headers={"content-type": TYPES.get(f.suffix, "text/plain"), "content-security-policy": CSP})
    else:
        await route.fulfill(status=404, body="")


async def main():
    async with async_playwright() as p:
        chrome = "/usr/bin/google-chrome"
        b = await p.chromium.launch(args=["--no-sandbox"], **({"executable_path": chrome} if os.path.exists(chrome) else {}))
        for mode in ("live", "down", "part"):
            pg = await b.new_page(viewport={"width": 1440, "height": 900})
            errs = []
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.on("console", lambda m: errs.append(m.text) if m.type == "error" else None)
            await pg.route("**/*", serve)
            await pg.add_init_script(f"window.__MODE = '{mode}';" + MOCK)
            await pg.goto("http://app.test/index.html"); await pg.wait_for_timeout(400)
            for w, h in ((1440, 900), (1024, 680)):
                await pg.set_viewport_size({"width": w, "height": h})
                for name in PAGES:
                    await pg.click(f'#side [data-page="{name}"]'); await pg.wait_for_timeout(80)
                    txt = await pg.inner_text("#main")
                    bad = [x for x in ("undefined", "NaN", "null", "could not be shown") if x in txt]
                    wide = await pg.evaluate("(() => { const m = document.getElementById('main'); return m.scrollWidth - m.clientWidth; })()")
                    check(len(txt.strip()) > 8 and not bad and wide <= 1, f"{mode} {w}: {name} draws and fits {bad or ''}")
            check(not errs, f"{mode}: no script or policy error " + str(errs[:2] if errs else ""))
            check(not await pg.evaluate("!!window.HACKED"), f"{mode}: hostile names stay text")
            if mode == "live":
                acts = "window.__calls.filter((c) => c[0] === 'action').length"
                await pg.set_viewport_size({"width": 1440, "height": 900})
                await pg.click('#side [data-page="containers"]')
                check(await pg.locator("#cBody .gr:not(.h)").count() == 15, "containers: 15 rows per page")
                await pg.fill("#cFilter", "web-one"); await pg.wait_for_timeout(80)
                check(await pg.locator("#cBody .gr:not(.h)").count() == 1, "containers: the filter finds one")
                btn = '[data-act="container.restart"][data-target="web-one"]'
                await pg.click(btn); await pg.wait_for_timeout(80)
                check(await pg.evaluate(acts) == 0, "restart: the first click only asks")
                await pg.click(btn); await pg.wait_for_timeout(80)
                check(await pg.evaluate(acts) == 1, "restart: the second click runs it")
                await pg.click('[data-ui="detail"][data-arg="web-one"]'); await pg.wait_for_timeout(600)
                check("line" in await pg.inner_text(".drawer"), "container panel opens with its log")
                await pg.keyboard.press("Escape"); await pg.wait_for_timeout(80)
                check(await pg.locator(".drawer").count() == 0, "container panel closes with Escape")
                await pg.click('#side [data-page="settings"]'); await pg.fill("#sKey", "test-only-value"); await pg.click('[data-ui="saveSettings"]'); await pg.wait_for_timeout(150)
                saved = await pg.evaluate("JSON.stringify(window.__calls.filter((c) => c[0] === 'save_prefs'))")
                await pg.click('[data-ui="customize"]'); await pg.click('[data-arg="mode:light"]'); await pg.wait_for_timeout(100)
                check(await pg.evaluate("document.documentElement.dataset.look") == "daylight", "customize: Light changes the window")
                check(await pg.evaluate("window.__calls.some((c) => c[0] === 'save_prefs' && c[1].prefs.ui && c[1].prefs.ui.mode === 'light')"), "customize: the choice is saved")
                await pg.keyboard.press("Escape"); await pg.keyboard.press("Control+k"); await pg.keyboard.type("storage"); await pg.keyboard.press("Enter"); await pg.wait_for_timeout(80)
                check(await pg.evaluate("window.NM.current") == "storage", "search: Ctrl K opens a page")
                check("pollMinutes" in saved and "test-only-value" not in saved, "settings are saved without the access code")
                starts = "window.__calls.filter((c) => c[0] === 'update_start').length"
                await pg.click('#side [data-page="settings"]'); await pg.wait_for_timeout(200)
                about = await pg.inner_text(".abt")
                check("Version 4.5.1" in about and "newest version" in about, "update: the version comes from the app and nothing is newer")
                check(await pg.locator('[data-ui="updateNow"]').count() == 0, "update: no button when nothing is newer")
                await pg.evaluate("window.__NEWER = '4.5.1'"); await pg.click('[data-ui="updateLook"]'); await pg.wait_for_timeout(200)
                check("4.5.1" in await pg.inner_text('[data-ui="updateNow"]') and await pg.evaluate(starts) == 0, "update: a newer version is offered, not started")
                await pg.evaluate("window.__BAD = true"); await pg.click('[data-ui="updateNow"]'); await pg.wait_for_timeout(200)
                check("not signed" in await pg.inner_text(".abt") and await pg.locator('[data-ui="updateNow"]').is_enabled(), "update: a refused setup is said plainly and can be tried again")
                await pg.evaluate("window.__BAD = false"); await pg.click('[data-ui="updateNow"]'); await pg.wait_for_timeout(200)
                check(await pg.evaluate(starts) == 2 and "setup is starting" in await pg.inner_text(".abt"), "update: the button starts the setup")
                check(await pg.locator('[data-ui="updateNow"]:not([disabled])').count() == 0, "update: it cannot be started twice")
            await pg.close()
        await b.close()
    print(f"RESULT {ok} OK, {fail} FAIL")
    sys.exit(1 if fail else 0)


asyncio.run(main())
