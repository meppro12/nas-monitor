# Help

## The app does not connect

| What you see | What to do |
|---|---|
| Server not reachable | On the server, run `curl http://127.0.0.1:30580/api/ping`. No answer: the agent is not running, start it. An answer: check the address in the app, the firewall of the server, or your VPN |
| The NAS Agent refused the key | The access code is wrong. Read it on the server with `sudo cat <folder of the agent>/token` and paste it in Settings |
| Server address not accepted | Only home and VPN addresses are allowed: 10.x, 172.16 to 172.31, 192.168.x, 100.64 to 100.127, `.local` and `.ts.net`. Begin with `http://` |

## The agent does not start

| What it says | What to do |
|---|---|
| No access code of 16 characters or more | Run it once with `--init` |
| agent.json cannot be read, line N | There is a typing mistake on that line, often a missing comma. Correct it and start again |
| port 30580: Address already in use | It runs already. Or another program has the port: put another number in a file named `port` beside the program |
| Permission denied | Run it with `sudo`. On TrueNAS, use a folder on a pool, not your home folder |

The agent writes to `agent.log` in its own folder.

## Questions

**Does it send anything to the internet?**
The app talks only to your server. The agent asks the registries of your containers whether an image has an update, and checks whether the internet works. Nothing goes to the author. See [PRIVACY.md](../PRIVACY.md).

**Can the app change my server?**
Only when you click: restart a container, update an app, make a snapshot, clean up. Actions that stop or change something ask for a second click.

**Why does the agent need root?**
Reading disk health, ZFS and Docker needs it. The source is in the folder [agent](../agent).

**Is there a version for Mac, Linux or a phone?**
The app is for Windows only. The agent runs on the server.

**Some values say "not known".**
The server does not have that sensor or that program, for example no graphics card or no `smartctl`.

**I forgot the access code.**
`sudo cat <folder of the agent>/token` shows it. For a new one, delete the file `token`, run `--init` again and restart the agent.

## Ask

[Open an issue](https://github.com/meppro12/nas-monitor/issues/new/choose). Never paste your access code, and hide addresses and names in pictures.
