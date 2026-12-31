# NAS Agent

The part of NAS Monitor that runs on the server. One program, no other software needed. It reads the server and does the actions you click in the app. Every request except "are you there" needs the access code.

**It runs as root**, because reading disks, ZFS and Docker needs that. Keep the access code private and read [SECURITY.md](../SECURITY.md) first.

| Server | What works |
|---|---|
| TrueNAS SCALE with Docker apps | Everything |
| Another Linux server, 64 bit Intel or AMD | Load, memory, network, temperatures, mounted disks, SMART, Docker, image updates. No TrueNAS alerts, jobs or app folders clean up |

## Install on TrueNAS

1. Make a folder on a pool, for example `/mnt/tank/apps/nas-agent`, that only root can change, and put the file `nas-agent` in it.
2. In the TrueNAS shell, with your own path:

   ```
   sudo chown -R root:root /mnt/tank/apps/nas-agent
   sudo chmod 755 /mnt/tank/apps/nas-agent/nas-agent
   sudo /mnt/tank/apps/nas-agent/nas-agent --init
   ```

   It prints the access code once. The code stays in the file `token` beside the program.
3. In TrueNAS: System, Advanced Settings, Init/Shutdown Scripts, Add. Type: Command. When: Post Init. Command:

   ```
   /mnt/tank/apps/nas-agent/nas-agent > /dev/null 2>&1 &
   ```
4. Restart the server, or start it now with `sudo sh -c '/mnt/tank/apps/nas-agent/nas-agent > /dev/null 2>&1 &'`.
5. In NAS Monitor type `http://<address of the server>:30580` and the access code.

## Install on another Linux server

Put the program in `/opt/nas-agent`, run `sudo /opt/nas-agent/nas-agent --init`, copy [nas-agent.service](nas-agent.service) to `/etc/systemd/system/` and run `sudo systemctl enable --now nas-agent`.

## Settings

`agent.json` beside the program. All of it is optional. Restart the agent after a change.

| Name | What it does |
|---|---|
| `listen` | One address to answer on, for example the VPN address. Empty: all of them |
| `web_address` | Address of the TrueNAS page, shown with its alerts |
| `must_run` | Containers that must always run: a stopped one becomes an issue |
| `apps_folder` | Folder that holds one folder per app |
| `backup_folders` | Folders with dated copies, checked for age and size |
| `set_aside_folder` | Where clean up moves folders without an app. Folders are offered only when this and `apps_folder` are set |
| `keep_folders` | Names of folders that are never offered |
| `job_words` | A TrueNAS cron job can be started from the app when its description holds one of these words. Jobs that delete, move, update or copy are always refused |

For people with their own scripts:

| Name | What it does |
|---|---|
| `script_folders` | Your scripts: a folder they name is never offered for clean up |
| `health_report` | A Markdown table "Check, State, Detail" with OK, WARN or FAIL. Each fault becomes an issue under the name Doctor |
| `health_job` | A word in the description of the cron job that writes that report. Use a description with "Doctor" to get the button in the app |
| `health_containers` | `{"name of a check": "container"}`: gives that fault a restart button |
| `boot_order_file`, `boot_order_log` | A start script with lines `TIER1="web db"`, and its log |
| `watchdog_script`, `watchdog_log` | A Python check, and its log with lines `2026-01-31 18:00 OK   disk: 40 %` |
| `health_log`, `action_log`, `status_note` | Files the agent writes: actions done, and a short state every 10 minutes |
| `alerts_file`, `night_report` | Files of your own scripts, shown in the log and on the jobs page |

Other: the port is 30580, or the number in a file `port` beside the program, or `NAS_AGENT_PORT`.

## Build and test

```
cargo test
cargo build --release
python3 tests/full_test.py target/release/nas-agent
python3 tests/guard_test.py target/release/nas-agent
python3 tests/plain_test.py target/release/nas-agent
```

The tests use a stand-in server and touch nothing of yours. The released file is built for musl, so it runs on any 64 bit Intel or AMD Linux.

## Remove

Take away the start command, stop the program and delete its folder.
