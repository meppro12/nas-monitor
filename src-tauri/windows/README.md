# The setup

One file: `installer.nsi`, a custom NSIS template for tauri-bundler (tag tauri-cli-v2.13.0). Per user.

## Turn it on
In `tauri.conf.json`: in `bundle.windows.nsis` add `"template": "windows/installer.nsi"`.

## Cases
| Case | What the person sees |
|---|---|
| New | Welcome, folder, choices, progress, finish |
| Update or repair | Same without the folder page; choices show what is set now |
| Older version | Says so, asks, default No. Silent and passive do not ask: they install it |

## Steps
Checking Windows, WebView2 (only if missing), Copying the new version, Checking the new program (present, exact size, version), Closing NAS Monitor, Keeping the old version, Putting the new version in place, Writing the Windows entry, Shortcuts, Start with Windows, Finished.

## When something fails
| Point | Result |
|---|---|
| Windows, folder, disk space, second setup | Stops, nothing changed |
| WebView2 | Stops, app files not changed |
| Copy or check | New files removed, installed version untouched |
| App will not close | Stops, installed version untouched |
| Swap, or Windows entry | Old files put back; app started again if setup closed it |
| Setup killed mid swap | Next run puts the old file back |
| Shortcut | Warning in the log, setup goes on |

The previous program stays as `nas-monitor.exe.old` until the next update or uninstall.

## Flags
`/S` silent, `/P` passive, `/UPDATE` no choices and no new shortcuts, `/NS` no new shortcuts, `/R` start after a silent or passive setup, `/ARGS` passed to the app, `/D=folder` new installs only. Uninstaller: `/S`, `/P`, `/UPDATE`, `/DELETEAPPDATA` (removes settings).

## Log
`%LOCALAPPDATA%\com.elkharraz.nasmonitor\logs\setup.log`. Uninstall with "remove settings": `%TEMP%\NAS Monitor uninstall.log`.

## Checked
Each release is installed, started and removed on a clean Windows machine by `tests/setup_test.ps1`, through `.github/workflows`. Checked by hand only: the pages of the setup, repair, going back to an older version, and removing the settings.
