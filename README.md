<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">NAS Monitor</h1>
<p align="center">See how your TrueNAS or Linux server is doing, from your Windows desktop.<br>It tells you when something is wrong, and helps you fix it.</p>
<p align="center">
<a href="https://github.com/meppro12/nas-monitor/releases"><b>Download</b></a> &nbsp;·&nbsp;
<a href="docs/INSTALL.md"><b>Install guide</b></a> &nbsp;·&nbsp;
<a href="docs/HELP.md"><b>Help</b></a>
</p>
<p align="center">
<a href="https://github.com/meppro12/nas-monitor/actions/workflows/check.yml"><img src="https://github.com/meppro12/nas-monitor/actions/workflows/check.yml/badge.svg" alt="Checks"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-blue" alt="MIT licence"></a>
</p>

![Dashboard](docs/dashboard.png)

> **Test version.** The app is new and not signed with a public certificate yet, so Windows shows a warning when you install it. The [install guide](docs/INSTALL.md) shows how to check the file first.

## What it does

- **Dashboard you arrange yourself**: move, add and resize widgets for processor, memory, temperature, graphics card, storage, containers, apps, backups, network and jobs.
- **The server as an electrical line**: every part is a feeder. A fault opens its breaker, so you see at once what is down.
- **Problems with a cause and a button**: restart a container, read its log, update an app, make a snapshot. Actions that stop or change something ask for a second click.
- **Notices that matter**: only for faults that stay open, with quiet hours, and a small view beside the clock.
- **Backups and disks watched**: copies that are too old or suddenly small, disks that start to wear out.
- **Eight themes**, five dark and three light.

| Storage | Containers |
|---|---|
| ![Storage](docs/storage.png) | ![Containers](docs/containers.png) |
| **Backups** | **Light theme** |
| ![Backups](docs/backups.png) | ![Light theme](docs/light.png) |

The pictures show example data.

## How it works

```
Windows computer                      Your server
+--------------+   home network    +--------------------+
| NAS Monitor  | <---------------> | NAS Agent, port    |
| the app      |   or your VPN     | 30580              |
+--------------+   access code     | reads disks, Docker|
                                   +--------------------+
```

There is no account and no cloud. The app talks only to your server.

## What you need

- **Computer:** Windows 10 or 11, 64 bit.
- **Server:** TrueNAS SCALE, or another 64 bit Intel or AMD Linux server. On a server that is not TrueNAS some parts stay empty: see the [guide of the agent](agent/README.md).

## Start

1. Put the agent on the server and copy the access code it shows.
2. Install the app on Windows.
3. Type the address of the server and the code.

Every step with its command: **[Install guide](docs/INSTALL.md)**.

## Safety

- Use it at home or over a VPN. Never open port 30580 to the internet.
- The agent runs as root and does only the actions on its list. Whoever has the access code can use them: keep it private.
- More: [SECURITY.md](SECURITY.md), [PRIVACY.md](PRIVACY.md), [CODE_SIGNING.md](CODE_SIGNING.md).

## Code signing

The setup is not signed with a public certificate yet. The project is applying to the [SignPath Foundation](https://signpath.org), which signs open source software free of charge. Once it is accepted: free code signing provided by SignPath.io, certificate by SignPath Foundation. The policy is in [CODE_SIGNING.md](CODE_SIGNING.md).

## For developers

| Folder | What is in it |
|---|---|
| `ui` | The window: plain HTML, CSS and JavaScript |
| `src-tauri` | The core of the app: Rust and Tauri 2 |
| `agent` | NAS Agent: Rust |
| `tests` | Tests of the window and of the setup |

Build the app on Windows with Rust and Node.js:

```
npx @tauri-apps/cli@2.13.0 build
```

Test it:

```
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cd ..
npm install --no-save jsdom
node tests/widgets_test.js all
node tests/own_test.js
```

The agent has its own tests, see [its guide](agent/README.md). Ideas and corrections are welcome: [CONTRIBUTING.md](CONTRIBUTING.md). What changed: [CHANGELOG.md](CHANGELOG.md).

## Licence

[MIT](LICENSE), copyright 2026 Mohamed El Kharraz. Work of others inside the app: [THIRD-PARTY.md](THIRD-PARTY.md).
TrueNAS and the names and logos of other products belong to their owners. This project is not connected to them.
