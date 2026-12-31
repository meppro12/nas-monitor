# Privacy

NAS Monitor collects nothing and sends nothing to its author.

- It connects only to the server address you type, and only to a private or VPN address.
- The access code is kept in Windows Credential Manager. It is never written to a settings file or a report.
- Settings, the look and recent notices are kept in the app folder of your Windows account.
- The setup downloads WebView2 from Microsoft when Windows does not have it yet.
- If you choose an update folder, the app looks there for a newer setup. It does not search the internet for updates.
- Laptop checks look only at the programs, folders and scheduled tasks you add yourself. The answers stay on the computer.
- Uninstalling can remove the settings too: choose this in the uninstaller.

NAS Agent, on the server:
- It asks the registries of your container images (for example Docker Hub and ghcr.io) whether an image has an update. They see the address of your home and the name of the image.
- Once a minute it opens a connection to a public name service, to see whether the internet works. It sends nothing about you.
- It keeps its readings and logs in its own folder on the server.
