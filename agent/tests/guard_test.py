#!/usr/bin/env python3
"""What is new in 3.2: backups, what happened, limits, automatic restart, stopped apps, all updates in one go. Usage: guard_test.py <agent program>"""
import os, sys
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "full_test.py")).read().split("\nP = start()\n")[0]
exec(compile(src, "full_test.py", "exec"))
def put(**k): x = state(); x.update(k); w(M + "/state.json", json.dumps(x))
def ev(*l): open(M + "/events", "a").write("".join(x + "\n" for x in l))
ids = lambda: {i["id"]: i for i in go("/api/issues")[1]["issues"]}
def until(f, n=60):
    for _ in range(n):
        v = f()
        if v: return v
        time.sleep(.5)
    return f()
now = int(time.time())
# dated copies: one good, one too old, one empty, one folder without a routine
def copies(d, days, size=50000, last=None):
    os.makedirs(R + d)
    for k in days:
        f = R + d + f"/db-{k}.sql.gz"; w(f, "x" * (last if last is not None and k == days[0] else size)); os.utime(f, (now - k * 86400 - 3600,) * 2)
copies("/mnt/data/backups/shop", range(5)); copies("/mnt/data/apps/money/backups", range(6, 12)); copies("/mnt/data/backups/web/daily", range(5), last=10); copies("/mnt/data/backups/once", range(2))
w(N + "Health.md", "Checked 25/12/2026 17:21 by Doctor\n| Check | State | Detail |\n|---|---|---|\n| Chat | FAIL | port 30432\nno answer |\n| Homepage | OK | fine |\n")
w(R + "/mnt/data/apps/scripts/watchdog.py", "print('x' * 900)"); w(R + "/mnt/data/apps/scripts/watchdog.log", "2026-12-28 18:00 OK   disk: 40 %\n2026-12-28 18:00 FAIL containers: stopped: web\n")
ms = lambda t: {"$date": t * 1000}
put(cloud=[{"id": 1, "description": "Shop to Google Drive", "enabled": True, "direction": "PUSH", "path": "/mnt/data/backups", "job": {"state": "SUCCESS", "time_finished": ms(now - 7200)}},
  {"id": 2, "description": "Photos", "enabled": True, "direction": "PUSH", "path": "/x", "job": {"state": "FAILED", "error": "token expired password=abc123", "time_finished": ms(now - 7200)}}, {"id": 3, "description": "Old", "enabled": False, "job": None}],
  jobs=[{"id": 5, "method": "cloudsync.sync", "arguments": [1], "state": "SUCCESS", "time_started": ms(now - 300), "time_finished": ms(now - 240), "progress": {}, "error": None}, {"id": 6, "method": "core.bulk", "arguments": [], "state": "SUCCESS", "time_started": ms(now - 300), "progress": {}}])
P = start()
try:
    ck(all(go("/api/" + r, tok="wrong")[0] == 401 for r in ("backup", "moment")), "the new routes refuse without the token")
    b = wait("/api/backup", lambda v: v.get("ok")); c = {x["folder"]: x["state"] for x in b["copies"]}
    ck(c == {"/mnt/data/backups/shop": "ok", "/mnt/data/apps/money/backups": "old", "/mnt/data/backups/web/daily": "empty"}, "dated copies judged: " + str(c))
    ck([x["state"] for x in b["cloud"]] == ["ok", "failed", "off"] and "abc123" not in json.dumps(b), "cloud copies, no secret shown"); ck(b["single_disk"] == [{"pool": "data", "disks": ["sda"]}], "one disk without a partner " + str(b["single_disk"]))
    ck([(x["name"], x["state"], x["count"]) for x in b["datasets"]] == [("data/apps", "ok", 3)], "snapshots per folder")
    i = until(lambda: (lambda d: d if "backup:cloud:2" in d and "backup:copy:apps/money/backups" in d else None)(ids())) or ids()
    ck({"backup:cloud:2", "backup:copy:apps/money/backups", "backup:copy:backups/web/daily"} <= set(i) and "backup:cloud:1" not in i, "backup alerts " + str([k for k in i if k[:6] == "backup"]))
    h = i["doctor:Chat"]; ck("no answer" in json.dumps(h) and not any(a.get("action") == "container.restart" for a in h["actions"]), "torn row read whole, no restart of a container that is not there")
    ck(act("watchdog.run", "now")[1]["text"] == "not passed: containers", "watchdog says only what did not pass")
    # a stopped TrueNAS app
    ck(act("app.stop", "immich")[0] == 422 and act("app.stop", "nope", confirm=True)[0] == 422, "stopping needs a second click, and a real app")
    r = act("app.stop", "immich", confirm=True); t = task(); ck(t["state"] == "done" and state()["app_state"] == "STOPPED", "app stopped " + str(t.get("step")))
    a = until(lambda: ids().get("app:immich"), 200); ck(a and a["level"] == "fail" and a["actions"][0]["action"] == "app.start", "a stopped app is reported " + str(a))
    act("app.start", "immich"); t = task(); ck(t["state"] == "done" and until(lambda: "app:immich" not in ids()), "app started, alert gone " + str(t.get("step")))
    # Docker does not answer for a moment: the alerts and what was handled stay
    act("issue.ack", "backup:cloud:2"); act("issue.ack", "container:gone"); w(M + "/docker_down", "x"); d = until(lambda: ids().get("docker"), 400); i = ids(); ck(d and "container:gone" in i and i["container:gone"]["ack"], "Docker silent: said so, and its alerts stay handled"); os.unlink(M + "/docker_down"); until(lambda: "docker" not in ids(), 200); ck("docker" not in ids() and ids()["container:gone"]["ack"], "and it goes on")
    # what happened
    ev("start\tweb\t", "die\tweb\t1", "exec_start: sh\tweb\t"); time.sleep(1.5); m = go(f"/api/moment?t={now}&minutes=20")[1]; x = [e["text"] for e in m["events"]]
    ck("web started" in x and "web ended with code 1" in x and "Copy to the cloud: done" in x and any("immich" in q for q in x) and not any("bulk" in q for q in x), "what happened " + str(x)); ck(m["events"] == sorted(m["events"], key=lambda e: e["t"]) and go("/api/moment")[0] == 400, "in order, and no time is refused")
    # limits
    ck(act("limits.set", "temp=41;minutes=1")[1]["ok"] and not act("limits.set", "temp=abc")[1]["ok"] and not act("limits.set", "zz=1")[1]["ok"] and act("limits.set", "cpu=5")[1]["ok"], "limits saved, nonsense refused")
    s = go("/api/all?hours=1")[1]; ck(s["settings"]["limits"]["temp"] == 41 and s["settings"]["limits"]["cpu"] == 20 and s["doctor"]["faults"] == 1, "limits and Doctor state in the main reading")
    a = until(lambda: ids().get("limit:temp"), 260); ck(a and "42" in json.dumps(a), "too warm for too long is reported " + str(a and a["cause"]))
    act("limits.set", "temp=0"); ck(until(lambda: "limit:temp" not in ids()), "limit off, alert gone")
    ck(act("limit.box", "web|0.05")[1]["ok"] and not act("limit.box", "we b|1")[1]["ok"], "memory limit of one container"); a = until(lambda: ids().get("limit:box:web"), 260); ck(a, "container above its limit is reported " + str(a and a["cause"]))
    # automatic restart: a crash is repaired, a stop by hand is respected
    ck(act("heal.set", "web|on")[1]["ok"] and go("/api/all")[1]["settings"]["heal"] == ["web"], "automatic restart on")
    ev("start\tweb\t", "die\tweb\t0", "stop\tweb\t"); time.sleep(.6); x = state(); x["containers"]["web"]["state"] = "exited"; w(M + "/state.json", json.dumps(x)); time.sleep(110); ck(state()["containers"]["web"]["state"] == "exited", "stopped by hand stays stopped")
    ev("start\tweb\t", "die\tweb\t1"); ck(until(lambda: state()["containers"]["web"]["state"] == "running", 280), "a crash is started again after 90 s")
    ck("auto.restart web | OK" in open(N + "Action Log.md").read(), "and written in the log")
    # all updates in one go
    wait("/api/updates", lambda v: v["checked"]); ck(act("update.all")[0] == 422, "all updates need a second click"); r = act("update.all", confirm=True); t = task(); x = state()
    ck(r[1]["task"] and t["state"] == "done" and x["immich"] == "1.15.0" and x["containers"]["web"]["img_id"].endswith("b" * 64) and any("before-updates" in s[0] for s in x["snaps"]), "both updated after a snapshot: " + str(t.get("step")))
    P.send_signal(signal.SIGTERM); ck(P.wait(5) == 0 and os.path.exists(H + "/moments.json"), "stops cleanly and keeps what happened"); put(immich="1.14.0", after="CRASHED", app_state="RUNNING"); P = start()
    ck("web started" in [e["text"] for e in go(f"/api/moment?t={now}&minutes=20")[1]["events"]], "what happened survives a restart")
    until(lambda: (go("/api/updates")[1]["apps"] or [{}])[0].get("upgrade")); act("update.all", confirm=True); t = task(); ck(t["state"] == "failed" and "Roll Back" in t["step"], "an app that does not run after its update is said plainly: " + str(t.get("step")))
finally:
    P.send_signal(signal.SIGTERM); P.wait(5); shutil.rmtree(T, ignore_errors=True)
print(f"RESULT {ok[0]} OK, {ok[1]} FAIL"); sys.exit(1 if ok[1] else 0)
