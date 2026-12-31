#!/usr/bin/env python3
"""An ordinary Linux server: no TrueNAS, no ZFS, no Docker, no settings file. Also --init. Usage: plain_test.py <agent program>"""
import json, os, shutil, signal, subprocess, sys, tempfile, time, urllib.error, urllib.request
prog = os.path.abspath(sys.argv[1]); H = tempfile.mkdtemp(); PORT = 30996; ok = [0, 0]
def ck(c, n): ok[0 if c else 1] += 1; print("  OK" if c else "  FAIL", n)
B = H + "/bin"; os.makedirs(B); os.symlink(shutil.which("df"), B + "/df")
env = {"NAS_AGENT_HOME": H, "NAS_AGENT_PORT": str(PORT), "PATH": B}
run = lambda *a: subprocess.run([prog, *a], env=env, capture_output=True, text=True, timeout=20)
r = run(); ck(r.returncode == 2 and "--init" in r.stderr, "no access code: it says what to do and does not start")
r = run("--init"); tok = open(H + "/token").read().strip(); ck(r.returncode == 0 and len(tok) == 64 and tok in r.stdout, "--init makes an access code")
ck(oct(os.stat(H + "/token").st_mode)[-3:] == "600" and oct(os.stat(H + "/agent.json").st_mode)[-3:] == "600", "only the owner reads them")
r = run("--init"); ck(open(H + "/token").read().strip() == tok and tok not in r.stdout, "a second --init changes nothing and shows no code")
keep = open(H + "/agent.json").read(); open(H + "/agent.json", "w").write("{ broken"); r = run(); ck(r.returncode == 2 and "agent.json" in r.stderr, "a broken settings file is said"); open(H + "/agent.json", "w").write(keep)
P = subprocess.Popen([prog], env=env)
def go(path, body=None, t=tok):
    q = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", data=None if body is None else json.dumps(body).encode(), headers={"Authorization": "Bearer " + t})
    try:
        with urllib.request.urlopen(q, timeout=60) as x: return x.status, json.loads(x.read())
    except urllib.error.HTTPError as e: return e.code, json.loads(e.read())
try:
    for _ in range(50):
        try: go("/api/ping"); break
        except OSError: time.sleep(.1)
    ck(go("/api/all", t="x")[0] == 401, "no answer without the code")
    a = go("/api/all?hours=1")[1]
    ck(a["system"]["plain"] and a["system"]["version"] and a["system"]["cores"] > 0 and a["system"]["physmem"] > 0 and "midclt_error" not in a["system"], "name and size of the server " + str(a["system"]))
    ck(a["alerts"] == [] and a["containers"] == [] and a["doctor"] is None, "what is not there stays empty")
    s = a["storage"]; ck(s["pools"] and all(p["plain"] and 0 <= p["cap"] <= 100 for p in s["pools"]), "mounted disks " + str([(p["name"], p["cap"]) for p in s["pools"]]))
    bad = [x for x in ("issues", "jobs", "apps", "updates", "backup", "activity", "history", "tasks", "internet", "snapshots", "uptime", "performance") if go("/api/" + x)[0] != 200]; ck(not bad, "every page answers " + str(bad))
    time.sleep(3); i = [x["id"] for x in go("/api/issues")[1]["issues"] if not x["id"].startswith(("poolfull", "internet", "dns", "ram"))]; ck(not i, "no false alarm " + str(i))
    ck(go("/api/action", {"action": "pool.scrub", "target": "/"})[0] == 422 and go("/api/action", {"action": "watchdog.run", "target": "now"})[0] == 422, "actions that cannot work are refused")
    with open("/dev/null"): c = go("/api/cleanup")[1]; ck(not any(g.get("items") for g in c.get("groups", [])), "clean up offers nothing " + str(c)[:120])
finally:
    P.send_signal(signal.SIGTERM); P.wait(5); shutil.rmtree(H, ignore_errors=True)
print(f"RESULT {ok[0]} OK, {ok[1]} FAIL"); sys.exit(1 if ok[1] else 0)
