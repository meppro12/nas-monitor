# Security

Please report a weakness in private: open a security advisory on GitHub (Security, Report a vulnerability). Do not open a public issue for it.

What the app relies on:
- It connects only to the address you typed. Redirects and proxies are not followed, so the access code goes nowhere else.
- The packages are compared with the public list of known weaknesses on every change.
- The window runs with a strict content policy and loads nothing from the internet.
- Names that come from the server are shown as text, never as code. This is tested.
- An update starts only when Windows calls its signature valid and it was made with the same certificate as the running app.
- NAS Agent runs as root on the server. Whoever has its access code can restart containers, update apps and clean up. Keep the code private.
- The app and the agent talk plain HTTP. Use them at home or over a VPN, and never open port 30580 to the internet. `listen` in `agent.json` limits the agent to one address.
- The agent runs only the actions on its list, never a shell, and slows down when too many arrive.
- Passwords and keys in logs are hidden before they leave the server, as far as they can be recognised.
- Actions that stop or change something need a second click.
