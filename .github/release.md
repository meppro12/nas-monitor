**Test version.** Not signed with a public certificate yet: Windows shows a warning. Compare the file with `SHA256SUMS.txt` before you open it.

| File | For |
|---|---|
| `NAS.Monitor.Setup.x.y.z.exe` | The app, Windows 10 or 11, 64 bit |
| `nas-agent-linux-x86_64.tar.gz` | The agent, TrueNAS SCALE or another 64 bit Linux server |
| `SHA256SUMS.txt` | Check numbers of both |

**Start here:** [Install guide](https://github.com/meppro12/nas-monitor/blob/main/docs/INSTALL.md). Problems: [Help](https://github.com/meppro12/nas-monitor/blob/main/docs/HELP.md). What is new: [Changes](https://github.com/meppro12/nas-monitor/blob/main/CHANGELOG.md).

Both files were built by GitHub from this source, and the setup was installed, started and removed on a clean Windows machine first. Check where a file comes from with `gh attestation verify <file> -R meppro12/nas-monitor`.

**Code signing:** the project is applying to the [SignPath Foundation](https://signpath.org) for free code signing. This version is not signed by it yet. See the [code signing policy](https://github.com/meppro12/nas-monitor/blob/main/CODE_SIGNING.md).
