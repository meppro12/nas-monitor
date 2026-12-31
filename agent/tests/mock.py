#!/usr/bin/env python3
"""Stands in for docker, zpool, zfs, midclt, smartctl, lsblk, nvidia-smi and curl. Keeps its state in $MOCK/state.json."""
import json, os, sys, time, fcntl
me, a = os.path.basename(sys.argv[0]), sys.argv[1:]
M = os.environ["MOCK"]; F = M + "/state.json"
lk = open(M + "/lock", "w"); 
if not (me == "docker" and a[:1] == ["events"]): fcntl.flock(lk, fcntl.LOCK_EX)
S = json.load(open(F)); J = lambda x: print(json.dumps(x))
def save(): open(F, "w").write(json.dumps(S))
def die(t, c=1): sys.stderr.write(t + "\n"); sys.exit(c)
open(M + "/calls.log", "a").write(me + " " + " ".join(a) + "\n")
def fid(n): return (n.encode().hex() + "0" * 64)[:64]
def insp(n, c):
    return {"Id": fid(n), "Name": "/" + n, "Created": "2026-12-01T10:00:00Z", "Image": c["img_id"], "RestartCount": 0,
        "State": {"Status": c["state"], "StartedAt": "2026-12-20T10:00:00Z", "ExitCode": c.get("exit", 0), "Restarting": False, "Health": {"Status": c["health"]} if c.get("health") else None},
        "HostConfig": {"RestartPolicy": {"Name": "unless-stopped"}}, "Config": {"Image": c["image"], "Labels": c.get("labels", {})}, "Mounts": c.get("mounts", []), "NetworkSettings": {"Networks": {"bridge": {}}}}
if me == "docker" and a[0] != "events" and os.path.exists(M + "/docker_down"): die("Cannot connect to the Docker daemon")
if me == "docker":
    C, I = S["containers"], S["images"]
    if a[0] == "events":
        seen = 0; lk.close()
        while True:
            try: L = open(M + "/events").read().split("\n")[:-1]
            except OSError: L = []
            for l in L[seen:]: print(l, flush=True)
            seen = len(L); time.sleep(.2)
    if a[0] == "ps":
        f = a[a.index("--format") + 1]
        for n, c in C.items():
            st = {"running": "Up 2 days" + (f" ({c['health']})" if c.get("health") else ""), "exited": f"Exited ({c.get('exit', 0)}) 3 days ago"}[c["state"]]
            if "json" in f: J({"ID": fid(n), "Names": n, "Image": c["image"], "State": c["state"], "Status": st, "Ports": c.get("ports", "")})
            else: print(f"{n}\t{c['state']}\t{st}")
    elif a[0] == "stats": J({"Name": "web", "CPUPerc": "1.5%", "MemUsage": "100MiB / 23GiB"})
    elif a[0] == "inspect":
        want = [x for x in a[1:] if x not in ("--type", "container")]
        out = [insp(n, c) for n, c in C.items() if n in want or fid(n) in want]; J(out)
        if len(out) < len(want): sys.exit(1)
    elif a[0] in ("start", "stop", "restart"): C[a[1]]["state"] = "exited" if a[0] == "stop" else "running"; save(); print(a[1])
    elif a[0] == "rm":
        n = a[-1]
        if C[n]["state"] == "running" and "-f" not in a: die("container is running")
        del C[n]; save(); print(n)
    elif a[0] == "logs": print("2026-12-25T10:00:00Z hello PASSWORD=hunter2")
    elif a[0] == "tag": 
        for i in I.values(): i["tags"] = [t for t in i["tags"] if t != a[2]]
        I[a[1]]["tags"].append(a[2]); save()
    elif a[0] == "image" and a[1] == "inspect":
        many = [x for x in a[2:] if x in I]
        x = a[-1]; k = x if x in I else next((i for i, v in I.items() if x in v["tags"]), None)
        if not k: die("no such image")
        if "-f" in a: print(k)
        else: J([{"Id": k, "RepoDigests": I[k]["digests"], "Created": "2026-11-01T00:00:00Z"} for k in (many or [k])])
    elif a[0] == "image" and a[1] == "rm":
        if any(c["img_id"] == a[-1] for c in C.values()): die("image is being used by running container")
        del I[a[-1]]; save()
    elif a[0] == "images":
        for k, v in I.items():
            for t in v["tags"] or ["<none>:<none>"]:
                r, g = t.rsplit(":", 1); J({"ID": k, "Repository": r, "Tag": g, "Size": "1.5GB", "CreatedSince": "3 weeks ago"})
    elif a[:2] == ["system", "df"]:
        J({"Type": "Images", "TotalCount": "3", "Active": "2", "Size": "4.5GB", "Reclaimable": "1.5GB (33%)"}); J({"Type": "Build Cache", "TotalCount": "9", "Active": "0", "Size": S["cache"], "Reclaimable": S["cache"]})
    elif a[0] == "builder": S["cache"] = "0B"; save()
    elif a[:2] == ["volume", "ls"]: print("\n".join(S["volumes"]))
    elif a[:2] == ["volume", "inspect"]: print("/nowhere")
    elif a[:2] == ["volume", "rm"]:
        if a[2] in S["volumes"]: S["volumes"].remove(a[2])
        S["gone"].append(a[2]); save()
    elif a[0] == "compose":
        svc = a[-1]; c = next(x for x in C.values() if x.get("labels", {}).get("com.docker.compose.service") == svc)
        if "pull" in a and "up" not in a:
            new = "sha256:" + "b" * 64
            for i in I.values(): i["tags"] = [t for t in i["tags"] if t != c["image"]]
            I[new] = {"tags": [c["image"]], "digests": ["x@sha256:newdigest"]}; save()
        if "up" in a:
            k = next(i for i, v in I.items() if c["image"] in v["tags"]); c["img_id"] = k
            c["state"] = "exited" if S.get("bad_new") and k.endswith("b" * 64) else "running"; c["exit"] = 1 if c["state"] == "exited" else 0; save()
    else: die("mock: " + " ".join(a))
elif me == "curl":
    u = a[-1]
    if "/token" in u: J({"token": "tok"})
    elif not any("Bearer" in x for x in a): print('HTTP/2 401\r\nwww-authenticate: Bearer realm="https://auth.test/token",service="s",scope="repository:x:pull"\r\n')
    else: print("HTTP/2 200\r\ndocker-content-digest: sha256:" + ("newdigest" if "web" in u else "same") + "\r\n")
elif me == "zpool":
    if a[0] == "list": 
        r = ["data", "1000000000000", "700000000000", "300000000000", "20", "70", "ONLINE"]; print("\t".join(r if "health" in a[-1] else r[:3]))
    elif a[0] == "status": print("  pool: data\n state: ONLINE\n  scan: scrub repaired 0B in 02:03:04 with 0 errors on Sun Dec 13 02:27:05 2026\nconfig:\n\n\tNAME        STATE     READ WRITE CKSUM\n\tdata        ONLINE       0     0     0\n\t  /dev/sda2  ONLINE       0     0     0\n\nerrors: No known data errors")
elif me == "zfs":
    if a[0] == "snapshot": S["snaps"].append([a[1], int(time.time()), 0]); save()
    elif a[0] == "destroy":
        d, l = a[1].split("@"); S["snaps"] = [s for s in S["snaps"] if s[0] not in [d + "@" + x for x in l.split(",")]]; save()
    elif "-S" in a: print("\n".join("\t".join(map(str, s)) for s in S["snaps"] if s[0].startswith(a[-1] + "@")))
    elif "snapshot" in a: print("\n".join("\t".join(map(str, s)) for s in S["snaps"]))
    elif a[-1].startswith("name,"): print("data\t700\t300\t1\t0\t1.10x\t/mnt/data\ndata/apps\t200\t300\t1\t0\t1.10x\t/mnt/data/apps")
    else:
        if a[-1].startswith("/"): print("data/apps")
        elif a[-1] in ("data", "data/apps"): print(a[-1])
        else: die("dataset does not exist")
elif me == "midclt":
    m = a[1]
    if m == "system.info": J({"version": "TrueNAS-SCALE-24.10.2.4", "uptime_seconds": 1000.5, "cores": 8, "model": "x", "physmem": 1, "timezone": "Africa/Casablanca", "system_product": "y"})
    elif m == "alert.list": J([{"uuid": "u1", "level": "WARNING", "klass": "SSHLoginFailures", "formatted": "1 failure", "datetime": {"$date": 1798200000000}, "dismissed": False}])
    elif m == "cronjob.query": J([{"id": 3, "description": "Home Doctor", "command": "python3 doctor.py", "enabled": True, "schedule": {"minute": "*/30", "hour": "*", "dom": "*", "month": "*", "dow": "*"}}, {"id": 4, "description": "Nightly backup", "command": "x", "enabled": True, "schedule": {}}])
    elif m == "initshutdownscript.query": J([{"command": "systemd-run /mnt/data/apps/startup/run.sh"}])
    elif m == "cronjob.run": J(5)
    elif m == "app.query": J([{"name": "immich", "state": S.get("app_state", "RUNNING"), "version": S["immich"], "latest_version": "1.15.0", "upgrade_available": S["immich"] != "1.15.0", "human_version": "v2_1.14", "metadata": {"app_version": "v2", "home": "https://immich.app"}}])
    elif m in ("app.upgrade", "app.start", "app.stop"): S["job"] = [m, int(time.time()), S.get("n", 0)]; save(); J(77)
    elif m == "core.get_jobs":
        ms = lambda t: {"$date": t * 1000}; S["n"] = S.get("n", 0) + 1; jb = S.get("job")
        if a[2] == "[]":
            J(([{"id": 77, "method": jb[0], "arguments": ["immich"], "state": "SUCCESS", "time_started": ms(jb[1]), "time_finished": ms(jb[1] + 1), "progress": {}, "error": None}] if jb else []) + S.get("jobs", []))
        else:
            done = S["n"] > jb[2] + 2
            if done and jb[0] == "app.upgrade": S["immich"] = "1.15.0"; S["app_state"] = S.get("after", "RUNNING")
            if done and jb[0] != "app.upgrade": S["app_state"] = "RUNNING" if jb[0] == "app.start" else "STOPPED"
            save(); J([{"id": 77, "state": "SUCCESS" if done else "RUNNING", "progress": {"percent": 40, "description": "Pulling"}}])
    elif m == "cloudsync.query": J(S.get("cloud", []))
    elif m == "replication.query": J([])
    elif m == "update.check_available": J({"status": "AVAILABLE", "version": "25.04.1"})
    else: J([])
elif me == "systemctl": print("ExecStart=x")
elif me == "smartctl":
    if "-t" in a: print("ok")
    else: J({"smart_status": {"passed": True}, "temperature": {"current": 28}, "power_on_time": {"hours": 100}, "ata_smart_attributes": {"table": [{"id": 5, "raw": {"value": 0}}]}})
elif me == "lsblk": J({"blockdevices": [{"name": "sda", "size": 1000, "model": "WD", "serial": "S", "type": "disk", "tran": "sata", "rota": True}, {"name": "zd0", "type": "disk", "size": 1}]})
elif me == "nvidia-smi":
    q = " ".join(a)
    if "compute-apps" in q: print("77, 1200, /usr/bin/ollama")
    elif "power.draw" in q: print("31.5, 75.0, [N/A]")
    else: print("Quadro, 12, 100, 5000, 40")
elif me == "ping": print("64 bytes from 192.168.1.1: icmp_seq=1 ttl=64 time=0.42 ms")
elif me == "smbstatus": J({"sessions": {"9": {"session_id": "9", "username": "anna", "remote_machine": "192.168.1.20", "session_dialect": "SMB3_11"}}, "tcons": {"1": {"service": "files", "session_id": "9", "machine": "192.168.1.20", "connected_at": "2026-12-25T09:12:00.1+00:00"}}, "open_files": {"/a": {}, "/b": {}}})
