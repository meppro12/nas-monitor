# Changes

## Next version
- Packages updated in the app and the agent.

## App 4.5.1
- Packages with known weaknesses updated.
- The access code goes only to the address you typed: no redirects, no proxy.
- No warning before a server is chosen. Clearer words on a server that is not TrueNAS.
- The setup no longer looks for a program of an older version in another folder.

## App 4.5.0, agent 3.3.0
- NAS Agent is part of the project. Everything about one server is in `agent.json`.
- `nas-agent --init` makes the access code and the settings file.
- The agent also reads a Linux server without TrueNAS, ZFS or Docker.
- Clean up never offers a folder that `agent.json` names.
- Removed from the agent: the document index and the check mode of an older app.

## App 4.4.0
- The same design on every page, a first start page, own names, own checks of the computer, a settings file.
- MIT licence.
