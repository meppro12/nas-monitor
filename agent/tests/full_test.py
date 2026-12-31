#!/usr/bin/env python3
"""The whole agent against a stand-in server: every route, every action, the way back after a bad update. Usage: full_test.py <agent program>"""
import json, os, shutil, signal, subprocess, sys, tempfile, time, urllib.error, urllib.request
here = os.path.dirname(os.path.abspath(__file__)); prog = os.path.abspath(sys.argv[1])
T = tempfile.mkdtemp(); R = T + "/root"; M = T + "/mock"; PORT = 30997; ok = [0, 0]
def ck(c, n):
    ok[0 if c else 1] += 1; print("  OK" if c else "  FAIL", n)
for d in ("mnt/data/apps/nas-agent", "mnt/data/apps/scripts", "mnt/data/apps/web", "mnt/data/apps/oldapp", "mnt/data/apps/gone", "mnt/data/notes/System", "proc/sys/kernel", "proc/net", "proc/77", "mnt/data/apps/hostvpn", "mnt/data/apps/startup", "sys/class/hwmon/hwmon0"): os.makedirs(R + "/" + d)
os.makedirs(M); B0 = T + "/bin"; os.makedirs(B0); shutil.copy(here + "/mock.py", B0 + "/mock"); os.chmod(B0 + "/mock", 0o755); [os.symlink("mock", B0 + "/" + x) for x in "docker zpool zfs midclt smartctl lsblk ping smbstatus nvidia-smi curl systemctl".split()]; N = R + "/mnt/data/notes/System/"
w = lambda p, t: open(p, "w").write(t)
H = R + "/mnt/data/apps/nas-agent"; w(H + "/token", "secret-token-0123456789\n"); w(R + "/mnt/data/apps/web/compose.yaml", "x"); w(R + "/mnt/data/apps/oldapp/f", "x" * 5000)
w(R + "/proc/77/cmdline", "/mnt/data/apps/hostvpn/bin/tailscaled\0--state=x"); w(R + "/mnt/data/apps/scripts/boot_order.sh", 'TIER1="web gone"\n'); w(N + "Health.md", "Checked 25/12/2026 17:21 by Doctor\n| Check | State | Detail |\n|---|---|---|\n| Mail service | FAIL | 120 s Timeout |\n"); w(N + "Health Log.md", "- 2026-12-25 16:00 | Bridge: OK to FAIL\n"); w(N + "Alerts.json", '{"items":[{"at":"x","source":"Doctor","text":"t"}]}')
for f, t in (("proc/stat", "cpu 1 1 1 9 0 0 0 0\ncpu0 1 1 1 9 0 0 0 0\n"), ("proc/meminfo", "MemTotal: 24000000 kB\nMemAvailable: 9000000 kB\n"), ("proc/net/dev", "a\nb\n eno1: 5 0 0 0 0 0 0 0 5 0\n"), ("proc/diskstats", ""), ("proc/loadavg", "0.5 0.4 0.3 1/2 3"), ("proc/uptime", "5 5"), ("proc/sys/kernel/hostname", "truenas\n"), ("proc/sys/kernel/osrelease", "6.6\n"), ("sys/class/hwmon/hwmon0/name", "coretemp\n"), ("sys/class/hwmon/hwmon0/temp1_input", "42000\n")): w(R + "/" + f, t)
lab = lambda s, d="/mnt/data/apps/web": {"com.docker.compose.project": s, "com.docker.compose.service": s, "com.docker.compose.project.working_dir": d, "com.docker.compose.project.config_files": d + "/compose.yaml"}
A = "sha256:" + "a" * 64; C = "sha256:" + "c" * 64; D = "sha256:" + "d" * 64; old = int(time.time()) - 60 * 86400
w(M + "/state.json", json.dumps({"cache": "2.6GB", "volumes": ["lost_vol"], "gone": [], "immich": "1.14.0", "snaps": [["data/apps@auto-1", old, 50], ["data/apps@manual-1", old, 50], ["data/apps@auto-2", int(time.time()), 5]],
  "containers": {"web": {"state": "running", "health": "", "image": "web:latest", "img_id": A, "labels": lab("web"), "ports": "0.0.0.0:8080->80/tcp, [::]:8080->80/tcp", "mounts": [{"Type": "bind", "Source": "/mnt/data/apps/web/d", "Destination": "/d", "RW": True}, {"Type": "volume", "Name": "web_v", "Source": "/x", "Destination": "/v", "RW": True}]},
    "gone": {"state": "exited", "exit": 1, "image": "db:1", "img_id": C, "labels": lab("gone", "/app/data/gone")}, "init": {"state": "exited", "exit": 0, "image": "db:1", "img_id": C}, "ix-immich-1": {"state": "running", "image": "ghcr.io/immich/server:v2", "img_id": C, "labels": {"com.docker.compose.project": "ix-immich"}}},
  "images": {A: {"tags": ["web:latest"], "digests": ["web@sha256:old"]}, C: {"tags": ["db:1", "ghcr.io/immich/server:v2"], "digests": ["db@sha256:same"]}, D: {"tags": [], "digests": []}}}))
w(H + "/agent.json", json.dumps({"must_run": [], "apps_folder": "/mnt/data/apps", "backup_folders": ["/mnt/data/backups"], "set_aside_folder": "/mnt/data/backups/Set aside", "keep_folders": ["startup"], "script_folders": ["/mnt/data/apps/scripts"], "job_words": ["doctor", "watchdog"], "health_job": "doctor", "boot_order_file": "/mnt/data/apps/scripts/boot_order.sh", "boot_order_log": "/mnt/data/apps/scripts/boot_order.log", "watchdog_script": "/mnt/data/apps/scripts/watchdog.py", "watchdog_log": "/mnt/data/apps/scripts/watchdog.log", "health_report": "/mnt/data/notes/System/Health.md", "health_log": "/mnt/data/notes/System/Health Log.md", "action_log": "/mnt/data/notes/System/Action Log.md", "status_note": "/mnt/data/notes/System/NAS Status.md", "alerts_file": "/mnt/data/notes/System/Alerts.json"}))
env = dict(os.environ, NAS_AGENT_ROOT=R, NAS_AGENT_HOME=H, NAS_AGENT_PORT=str(PORT), MOCK=M, NAS_AGENT_FAST="1", PATH=B0 + ":" + os.environ["PATH"])
def start(): 
    q = subprocess.Popen([prog], env=env)
    for _ in range(50):
        try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/api/ping", timeout=2); return q
        except OSError: time.sleep(.1)
    print("  FAIL agent did not start"); sys.exit(1)
def go(path, body=None, tok="secret-token-0123456789"):
    r = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", data=None if body is None else json.dumps(body).encode(), headers={"Authorization": "Bearer " + tok})
    try:
        with urllib.request.urlopen(r, timeout=60) as x: return x.status, json.loads(x.read())
    except urllib.error.HTTPError as e: return e.code, json.loads(e.read())
act = lambda a, t="", **k: go("/api/action", dict({"action": a, "target": t}, **k))
def task():
    for _ in range(120):
        t = go("/api/tasks")[1]
        if t and t[0]["state"] != "running": return t[0]
        time.sleep(.3)
    return {}
state = lambda: json.load(open(M + "/state.json"))
def wait(path, good, n=60):
    for _ in range(n):
        v = go(path)[1]
        if good(v): return v
        time.sleep(.3)
    return v
# a name server of its own, when this test may open port 53
def names():
    import socket, threading
    try: u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); u.bind(("127.0.0.77", 53))
    except OSError: return False
    def loop():
        while True:
            q, who = u.recvfrom(600); u.sendto(q[:2] + b"\x81\x80" + q[4:6] + b"\0\1\0\0\0\0" + q[12:] + b"\xc0\x0c\0\1\0\1\0\0\0\x3c\0\4\1\2\3\4", who)
    threading.Thread(target=loop, daemon=True).start(); return True
w(R + "/etc/resolv.conf", "nameserver 127.0.0.77\n") if os.path.isdir(R + "/etc") else (os.makedirs(R + "/etc"), w(R + "/etc/resolv.conf", "nameserver 127.0.0.77\n")); NAMES = names()
w(R + "/proc/net/route", "h\nbr0\t00000000\t0101A8C0\t3\t0\t0\t0\t00000000\n"); w(R + "/proc/77/stat", "77 (tailscaled) S 1 " + "0 " * 9 + "150 50 0 0 20 0 1 0 100 1000000 2560 1\n")
P = start()
if "--serve" in sys.argv:   # keep it running for a test of the app window
    print("READY", M, flush=True)
    try: sys.stdin.read()
    finally: P.send_signal(signal.SIGTERM); P.wait(5); shutil.rmtree(T, ignore_errors=True)
    sys.exit(0)
try:
    routes = "all live system storage containers jobs activity issues apps history uptime tasks updates logtail remove cleanup lostspace library check/request performance internet clients snapshots stream".split()
    ck(all(go("/api/" + r, tok="wrong")[0] == 401 for r in routes) and go("/api/action", {}, "x")[0] == 401 and go("/api/cleanup/preview", {}, "")[0] == 401, "every route refuses without the token")
    ck(go("/api/nothing")[0] == 404, "unknown path")
    q = go("/api/performance")[1]; ck(q["processes"] == 1 and q["by_mem"][0]["name"] == "tailscaled" and q["gpu_apps"][0]["name"] == "ollama" and q["gpu_power"] == {"watt": 31.5, "limit": 75.0, "fan": None}, "performance")
    q = wait("/api/internet", lambda v: v.get("now")); ck(q["gateway"] == "192.168.1.1" and q["now"]["router"] == 0.4 or q["now"]["router"] == 0.42, "internet watch: router"); ck(not NAMES or q["now"]["names"] is not None, "internet watch: name lookup " + str(q["now"])); ck(q["day"]["readings"] == 1 and q["outages"] == [], "internet watch: figures")
    q = go("/api/clients")[1]; ck(q["clients"][0]["user"] == "anna" and q["clients"][0]["shares"] == ["files"] and q["open_files"] == 2, "who is connected")
    q = go("/api/snapshots?name=data/apps")[1]; ck(q["count"] == 3 and q["snapshots"][0]["name"] and go("/api/snapshots?name=-r")[1]["ok"] is False, "snapshots of one dataset")
    a = go("/api/all?hours=1")[1]
    ck(a["agent"].startswith("3.") and "utc_offset_s" in a["system"] and a["system"]["uptime_s"] == 5 and a["system"]["version"] == "TrueNAS-SCALE-24.10.2.4" and a["system"]["hostname"] == "truenas", "system")
    ck(a["storage"]["pools"][0]["cap"] == 70 and a["storage"]["snapshot_total"] == 3 and a["storage"]["disks"][0]["pool"] == "data" and len(a["storage"]["disks"]) == 1, "storage and disks")
    web = next(c for c in a["containers"] if c["name"] == "web"); ck(web["ports"] == ["8080"] and web["project"] == "web" and web["tier"] == "Tier 1" and web["mounts"][1]["name"] == "web_v", "containers")
    ck(a["jobs"]["cron"][0]["schedule"] == "*/30 * * * *" and a["alerts"][0]["time"] == 1798200000 and a["activity"][0]["source"] == "Health log", "jobs, alerts, activity")
    ck(a["uptime"]["web"]["pct"] == 100 and "init" not in a["uptime"] and a["uptime"]["gone"]["pct"] == 0, "uptime")
    time.sleep(11); l = go("/api/live")[1]["live"]; ck(l["temp"] == 42 and l["gpu"]["util"] == 12 and l["mem"]["total"] == 24000000 * 1024, "live readings"); ck(go("/api/history?range=24h")[1]["points"] and go("/api/history")[1]["alerts"], "history")
    i = wait("/api/issues", lambda v: len(v["issues"]) > 1 and v["jobs"]); ids = [x["id"] for x in i["issues"]]; ck("doctor:Mail service" in ids and "truenas:SSHLoginFailures:u1" in ids and i["jobs"][0]["runnable"] and not i["jobs"][1]["runnable"], "issues and safe jobs")
    ck(act("issue.ack", "doctor:Mail service")[1]["ok"] and next(x for x in go("/api/issues")[1]["issues"] if x["id"].startswith("doctor"))["ack"], "acknowledge")
    ck(act("issue.snooze", "truenas:SSHLoginFailures:u1")[1]["ok"] and next(x for x in go("/api/issues")[1]["issues"] if x["id"].startswith("truenas"))["snoozed_until"], "snooze")
    lt = go("/api/logtail?name=web")[1]; ck(lt["ok"] and "hunter2" not in lt["text"], "log with the password hidden"); ck(not go("/api/logtail?name=-x")[1]["ok"], "bad name refused")
    ck(act("container.restart", "web")[1]["ok"] and act("container.restart", "web")[0] == 429 and act("container.start", "nope")[0] == 422 and act("container.start", "--help")[0] == 422, "restart, pace, unknown names")
    ck(act("disk.short", "sda")[1]["ok"] and act("disk.short", "sda1")[0] == 422 and act("dataset.snapshot", "data/apps")[1]["ok"] and act("job.run", "4")[0] == 422, "disk test, snapshot, unsafe job refused")
    u = wait("/api/updates", lambda v: v["checked"]); s = {c["name"]: c["status"] for c in u["containers"]}; ck(s["web"] == "update" and s["gone"] == "current" and u["system"]["new"] == "25.04.1" and u["apps"][0]["upgrade"], "updates found " + str(s))
    dg = next(c for c in u["containers"] if c["name"] == "web")["digest"]; act("update.ignore", "container:web:" + dg); ck(next(c for c in go("/api/updates")[1]["containers"] if c["name"] == "web")["ignored"], "ignore a version")
    ck(act("update.container", "web")[0] == 422, "update needs a second click")
    ck("TrueNAS app" in act("update.container", "ix-immich-1", confirm=True)[1]["text"], "container of a TrueNAS app refused"); ck("not on the server" in act("update.container", "gone", confirm=True)[1]["text"], "missing compose file refused")
    x = state(); x["bad_new"] = True; w(M + "/state.json", json.dumps(x))
    r = act("update.container", "web", confirm=True); t = task(); ck(r[1]["task"] and t["state"] == "failed" and "old version is back" in t["step"] and state()["containers"]["web"] ["img_id"] == A and state()["containers"]["web"]["state"] == "running", "a bad update goes back: " + str(t.get("step")))
    P.send_signal(signal.SIGTERM); ck(P.wait(5) == 0 and os.path.exists(H + "/uptime.json") and os.path.exists(H + "/internet.json"), "stops cleanly and saves"); P = start()
    x = state(); x["bad_new"] = False; w(M + "/state.json", json.dumps(x))
    act("update.container", "web", confirm=True); t = task(); ck(t["state"] == "done" and state()["containers"]["web"]["img_id"].endswith("b" * 64), "good update: " + str(t.get("step")))
    act("update.app", "immich", confirm=True); t = task(); ck(t["state"] == "done" and state()["immich"] == "1.15.0", "TrueNAS app update")
    pv = go("/api/remove?name=web")[1]; ck(pv["volumes"][0]["name"] == "web_v" and pv["folder"]["path"] == "/mnt/data/apps/web" and pv["folder"]["dataset"] == "data/apps", "what goes with a container")
    ck(act("container.remove", "web", confirm=True, mode="all", confirm_name="wen")[0] == 422 and "web" in state()["containers"], "wrong name typed: nothing removed")
    c = wait("/api/cleanup", lambda v: "groups" in v); G = {g["key"]: [i["name"] for i in g["items"]] for g in c["groups"]}
    ck(G["folders"] == ["/mnt/data/apps/oldapp"] and G["volumes"] == ["lost_vol"] and G["stopped"] == ["gone", "init"] and len(G["dangling"]) == 2 and G["snapshots"] == ["data/apps"], "clean up list " + str(G))
    ck(go("/api/cleanup/preview", {"items": ["folder|/mnt/data/apps/web"]})[1]["ok"] is False, "only listed items")
    ids = [i["id"] for g in c["groups"] if g["key"] in ("dangling", "cache", "folders", "volumes", "snapshots") for i in g["items"]]
    q = go("/api/cleanup/preview", {"items": ids})[1]; ck(act("cleanup.apply", confirm=True, preview_id="zzz")[0] == 422, "no preview, no cleaning")
    time.sleep(0); P.send_signal(signal.SIGTERM); P.wait(5); P = start(); c = wait("/api/cleanup", lambda v: "groups" in v); q = go("/api/cleanup/preview", {"items": ids})[1]
    act("cleanup.apply", confirm=True, preview_id=q["preview_id"]); t = task(); x = state(); B = R + "/mnt/data/backups/Set aside"
    ck(t["state"] == "done" and not os.path.exists(R + "/mnt/data/apps/oldapp") and os.listdir(B)[0].startswith("oldapp ") and x["cache"] == "0B" and x["volumes"] == [] and [s[0] for s in x["snaps"] if "auto" in s[0]] == ["data/apps@auto-2"] and any("manual-1" in s[0] for s in x["snaps"]) and len(x["images"]) == 2, "cleaned, folder moved, manual snapshot kept: " + str(t.get("step")))
    r = act("container.remove", "web", confirm=True, mode="all", confirm_name="web"); t = task(); x = state(); ck(t["state"] == "done" and "web" not in x["containers"] and "web_v" in x["gone"] and any("before-remove-web" in s[0] for s in x["snaps"]) and any(d.startswith("web ") for d in os.listdir(B)), "removed after a snapshot, folder moved: " + str(t.get("step")))
    s = urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{PORT}/api/stream", headers={"Authorization": "Bearer secret-token-0123456789"}), timeout=15); s.readline(); s.readline(); m = json.loads(s.readline()[6:]); s.close(); ck(m["containers"] and "issues" in m, "live stream")
    ck("hostvpn" in os.listdir(R + "/mnt/data/apps") and "startup" in os.listdir(R + "/mnt/data/apps"), "folders of host programs never offered")
    log = open(N + "Action Log.md").read() + open(N + "Health Log.md").read(); ck("update.container web | OK" in log and "container.remove web" in log and "secret-token-0123456789" not in log, "logs written")
    calls = open(M + "/calls.log").read(); ck("prune -a" not in calls and "volume prune" not in calls and "zfs destroy -r" not in calls and "-R" not in calls.split(), "no wide deletes")
finally:
    P.send_signal(signal.SIGTERM); P.wait(5); shutil.rmtree(T, ignore_errors=True)
print(f"RESULT {ok[0]} OK, {ok[1]} FAIL"); sys.exit(1 if ok[1] else 0)
