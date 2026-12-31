# Install, step by step

It takes about 10 minutes. You do two things: put **NAS Agent** on the server, then the **app** on your Windows computer.

All files are on the [releases page](https://github.com/meppro12/nas-monitor/releases). Version 4.5.1 is used below: for a newer one, change the number.

## 1. The server

### TrueNAS SCALE

1. Open the TrueNAS page, then **System, Shell**.
2. Choose a folder on one of your pools. Replace `tank` with the name of your pool:

   ```
   sudo mkdir -p /mnt/tank/apps
   cd /mnt/tank/apps
   ```
3. Download the agent and unpack it. This makes the folder `nas-agent`:

   ```
   sudo curl -fLO https://github.com/meppro12/nas-monitor/releases/download/v4.5.1/nas-agent-linux-x86_64.tar.gz
   sudo tar -xzf nas-agent-linux-x86_64.tar.gz --no-same-owner
   ```
4. Make your access code:

   ```
   sudo ./nas-agent/nas-agent --init
   ```

   **Copy the code it shows.** You need it in the app. Keep it private.
5. Start the agent:

   ```
   sudo sh -c '/mnt/tank/apps/nas-agent/nas-agent > /dev/null 2>&1 &'
   ```
6. Check that it answers:

   ```
   curl http://127.0.0.1:30580/api/ping
   ```

   You should see `"ok":true`.
7. Make it start at every boot: **System, Advanced Settings, Init/Shutdown Scripts, Add**.
   - Type: **Command**
   - Command: `/mnt/tank/apps/nas-agent/nas-agent > /dev/null 2>&1 &`
   - When: **Post Init**

### Another Linux server

For a 64 bit Intel or AMD server with systemd:

```
cd /tmp
curl -fLO https://github.com/meppro12/nas-monitor/releases/download/v4.5.1/nas-agent-linux-x86_64.tar.gz
sudo tar -xzf nas-agent-linux-x86_64.tar.gz -C /opt --no-same-owner
sudo /opt/nas-agent/nas-agent --init
sudo cp /opt/nas-agent/nas-agent.service /etc/systemd/system/
sudo systemctl enable --now nas-agent
curl http://127.0.0.1:30580/api/ping
```

Copy the access code that `--init` shows.

## 2. The Windows app

1. Download `NAS.Monitor.Setup.4.5.1.exe` from the [releases page](https://github.com/meppro12/nas-monitor/releases).
2. Compare the file before you open it. In PowerShell:

   ```powershell
   Get-FileHash "$HOME\Downloads\NAS.Monitor.Setup.4.5.1.exe"
   ```

   The result must be the same as the line in `SHA256SUMS.txt` on the release page. Capital and small letters do not matter.
3. Open it. The app has no public certificate yet, so Windows shows **Windows protected your PC**. If the number in step 2 was the same, choose **More info**, then **Run anyway**. If it was not the same, delete the file.
4. Follow the setup. It installs for you only and needs no administrator.
5. On the welcome page, type the address of your server with the port, for example `http://192.168.1.10:30580`, and the access code. Choose **Connect**.

![Welcome page](welcome.png)

## 3. Good to know

- **Away from home:** use a VPN such as Tailscale, ZeroTier or WireGuard, and type the VPN address of the server. Never open port 30580 to the internet.
- **More checks:** backup folders, containers that must run, and clean up of old app folders are switched on in `agent.json` on the server. The list is in the [guide of the agent](../agent/README.md).
- **Something does not work:** see [Help](HELP.md).

## Update

- **App:** download the new setup and run it. Your settings stay.
- **Agent:** stop it, unpack the new file over the old one, start it. Your code and settings stay, because the download does not contain them.

  ```
  sudo pkill -x nas-agent
  cd /mnt/tank/apps
  sudo tar -xzf nas-agent-linux-x86_64.tar.gz --no-same-owner
  sudo sh -c '/mnt/tank/apps/nas-agent/nas-agent > /dev/null 2>&1 &'
  ```

  With systemd, use `sudo systemctl stop nas-agent` and `sudo systemctl start nas-agent`.

## Remove

- **App:** Windows Settings, Apps, NAS Monitor, Uninstall.
- **Agent:** delete the Init/Shutdown script (or run `sudo systemctl disable --now nas-agent`), stop it with `sudo pkill -x nas-agent`, then delete its folder.
