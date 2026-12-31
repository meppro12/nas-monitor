"use strict";
/* A readable name for well known containers, with the original icon of the app. Own names come from Settings (prefs.names).
   Row: match in the container name (without ix-), shown name, what it is, icon in icons/, or null with symbol and colour. */
window.NM_NAMES = (function () {
const G = {
  bolt: '<path d="M13 2 4 14h7l-1 8 9-12h-7Z"/>',
  tools: '<path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.4-.6-.6-2.4Z"/>',
  draw: '<path d="M3 21l3-1 11-11-2-2L4 18Z"/><path d="m14 6 2 2"/><path d="M14 21h7"/>',
  route: '<circle cx="6" cy="6" r="2"/><circle cx="18" cy="18" r="2"/><path d="M8 6h6a4 4 0 0 1 0 8h-4a4 4 0 0 0 0 8h6"/>',
  read: '<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4M9.5 12h6M9.5 15.5h6"/>',
  receipt: '<path d="M6 3h12v18l-3-2-3 2-3-2-3 2z"/><path d="M9 8h6M9 12h6"/>',
  dash: '<rect x="3" y="3" width="7" height="8" rx="1.5"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="14" y="12" width="7" height="9" rx="1.5"/><rect x="3" y="15" width="7" height="6" rx="1.5"/>',
  power: '<path d="M12 3v9"/><path d="M6.5 7a8 8 0 1 0 11 0"/>',
  chart: '<path d="M4 20V10M10 20V4M16 20v-8M21 20H3"/>',
  coins: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v10M9 9.5h4.5a2 2 0 0 1 0 4H10a2 2 0 0 0 0 0h5"/>',
  link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
  box: '<path d="M21 16V8l-9-5-9 5v8l9 5 9-5Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>',
};
const ROWS = [
  [/^erpnext-(db|mariadb)/, "ERPNext database", "MariaDB", "mariadb"],
  [/^erpnext-redis/, "ERPNext cache", "Redis", "redis"],
  [/^erpnext/, "ERPNext", "Business software", "erpnext"],
  [/^ollama/, "Ollama", "Local AI models", "ollama"],
  [/^omniroute/, "OmniRoute", "Model router", "omniroute"],
  [/^hermes/, "Hermes Agent", "AI agent", "hermes"],
  [/^playwright/, "Playwright", "Test browser", "chromium"],
  [/^crawl4ai/, "Crawl4AI", "Web reader", "crawl4ai"],
  [/^searxng/, "SearXNG", "Private web search", "searxng"],
  [/uptime-kuma/, "Uptime Kuma", "Status page", "uptime-kuma"],
  [/^homepage/, "Homepage", "Server start page", "homepage"],
  [/^nas-agent/, "NAS Agent", "Feeds this app", "truenas"],
  [/^forgejo/, "Forgejo", "Git server", "forgejo"],
  [/^jellyfin/, "Jellyfin", "Films and series", "jellyfin"],
  [/^immich.*(pgvecto|postgres)/, "Immich database", "PostgreSQL", "postgresql"],
  [/^immich.*redis/, "Immich cache", "Redis", "redis"],
  [/^immich/, "Immich", "Photos", "immich"],
  [/^navidrome/, "Navidrome", "Music", "navidrome"],
  [/^metube/, "MeTube", "Video downloads", "metube"],
  [/^(tubearchivist|tube-archivist)/, "Tube Archivist", "Video archive", "tube-archivist"],
  [/^dawarich.*postg/, "Dawarich database", "PostGIS", "postgresql"],
  [/^dawarich.*redis/, "Dawarich cache", "Redis", "redis"],
  [/^dawarich/, "Dawarich", "Location history", "dawarich"],
  [/^passbolt.*mariadb/, "Passbolt database", "MariaDB", "mariadb"],
  [/^passbolt/, "Passbolt", "Passwords", "passbolt"],
  [/^vaultwarden.*postgres/, "Vaultwarden database", "PostgreSQL", "postgresql"],
  [/^vaultwarden/, "Vaultwarden", "Passwords", "vaultwarden"],
  [/^rust-?desk/, "RustDesk", "Remote desktop", "rustdesk"],
  [/^(arcane|dockge).*prox/, "Docker proxy", "Docker access", "docker"],
  [/docker-?proxy|socket-proxy/, "Docker proxy", "Docker access", "docker"],
  [/^arcane/, "Arcane", "Docker manager", "arcane"],
  [/^dockge/, "Dockge", "Compose manager", "dockge"],
  [/^homarr/, "Homarr", "Dashboard", "homarr"],
  [/^docling/, "Docling", "Reads documents", "docling"],
  [/^docuseal/, "DocuSeal", "Signatures", "docuseal"],
  [/^duplicati/, "Duplicati", "Backups", "duplicati"],
  [/^firefly-(db|mariadb|postgres)/, "Firefly database", "Database", "mariadb"],
  [/^firefly/, "Firefly III", "Money", "firefly-iii"],
  [/^flaresolverr/, "FlareSolverr", "Page helper", "flaresolverr"],
  [/^glances/, "Glances", "System monitor", "glances"],
  [/^grafana/, "Grafana", "Charts", "grafana"],
  [/^prometheus|^node_exporter|^node-exporter/, "Prometheus", "Measurements", "prometheus"],
  [/^cadvisor/, "cAdvisor", "Container measurements", "cadvisor"],
  [/^netdata/, "Netdata", "System monitor", "netdata"],
  [/^(nginx-proxy-manager|npm)/, "Proxy Manager", "Web addresses", "nginx-proxy-manager"],
  [/^(receipts-)?paperless-gpt|^receipts-gpt/, "Receipts reader", "Paperless GPT", "paperless-gpt"],
  [/^receipts-paperless|^paperless/, "Paperless", "Documents and receipts", "paperless-ngx"],
  [/^qbittorrent/, "qBittorrent", "Downloads", "qbittorrent"],
  [/^sonarr/, "Sonarr", "Series", "sonarr"], [/^radarr/, "Radarr", "Films", "radarr"], [/^lidarr/, "Lidarr", "Music", "lidarr"],
  [/^prowlarr/, "Prowlarr", "Sources", "prowlarr"], [/^bazarr/, "Bazarr", "Subtitles", "bazarr"], [/^recyclarr/, "Recyclarr", "Quality rules", "recyclarr"], [/^unpackerr/, "Unpackerr", "Unpacks downloads", "unpackerr"],
  [/^stirling/, "Stirling PDF", "PDF tools", "stirling-pdf"],
  [/^tailscale/, "Tailscale", "VPN", "tailscale"], [/^zerotier/, "ZeroTier", "VPN", "zerotier"],
  [/^whisper/, "Whisper", "Speech to text", "openai"],
  [/redis/, "Redis", "Cache", "redis"], [/postgres|pgvecto|postgis/, "PostgreSQL", "Database", "postgresql"], [/mariadb/, "MariaDB", "Database", "mariadb"],
  [/^truenas$/, "TrueNAS", "The server", "truenas"],
];
const ICONS = new Set(ROWS.map((r) => r[3]).filter(Boolean).concat("claude", "telegram", "rust"));
const clean = (name) => String(name || "").toLowerCase().replace(/^ix-/, "");
/* own names, "title | what it is | icon or symbol", for one container or for all that start with it; the longest match wins */
function own(n) {
  const all = ((window.NM || {}).prefs || {}).names || {}, hit = Object.keys(all).filter((k) => n === k || n.startsWith(k + "-") || n.startsWith(k + "_")).sort((a, b) => b.length - a.length)[0];
  if (!hit) return null;
  const [title, sub, mark] = String(all[hit]).split("|").map((x) => x.trim()), file = ICONS.has(mark);
  return title ? { title, sub: sub || "", mark: mark || "", icon: file ? mark : null, glyph: file ? "" : G[mark] || "" } : null;
}
function known(name) {
  const n = clean(name), mine = own(n), base = common(n);
  if (!mine) return base;
  return { title: mine.title, sub: mine.sub || base.sub, icon: mine.icon || (mine.glyph ? null : base.icon), glyph: mine.glyph || base.glyph || G.box, color: "" };
}
function common(n) {
  const r = ROWS.find((x) => x[0].test(n));
  if (r) return { title: r[1], sub: r[2], icon: r[3], glyph: r[3] ? "" : G[r[4]] || G.box, color: r[5] || "" };
  const word = n.replace(/-\d+$/, "").split(/[-_]/)[0] || "?";
  return { title: word[0].toUpperCase() + word.slice(1), sub: "", icon: null, glyph: G.box, color: "" };
}
/* a container that ended with code 0 while others of its app run is a start-up job that finished, not a stopped service */
function done(c, all) {
  return c.state === "exited" && (c.exit === 0 || /^Exited \(0\)/.test(String(c.status || ""))) && !!c.project && all.some((o) => o !== c && o.project === c.project && o.state === "running");
}
/* the health log repeats every action of this app: one line per action is enough, in plain words */
const WORDS = { "container.start": "started", "container.stop": "stopped", "container.restart": "restarted", "pool.scrub": "scrub started", "dataset.snapshot": "snapshot taken", "job.run": "job started", "watchdog.run": "checked", "app.start": "started", "app.stop": "stopped", "auto.restart": "failed, restarted by itself" };
function events(all) {
  return all.filter((e) => !(e.source === "Health log" && /^NAS Monitor: /.test(String(e.text || "")))).map((e) => {
    if (e.ok == null && e.source === "Health log") {
      const t = String(e.text || "");
      if (/ to (FAIL|WARN)\b/.test(t)) return Object.assign({}, e, { ok: false });
      if (/ to OK\b/.test(t)) return Object.assign({}, e, { ok: true });
    }
    /* the end of an update or a clean up: say what it was about */
    if (/^(update\.|cleanup|container\.remove)/.test(e.action || "")) return Object.assign({}, e, { text: (e.action === "update.all" ? "All updates" : /^cleanup/.test(e.action) ? "Clean up" : known(e.target).title) + ": " + (e.ok === false ? "did not work, " : "") + String(e.text || "") });
    if (!e.action || !WORDS[e.action] || /finished|did not/i.test(String(e.text || ""))) return e;
    const box = /^(container|app|auto)/.test(e.action), what = e.action === "watchdog.run" ? "Watchdog" : e.action === "job.run" ? String(e.text || "").replace(/^started '(.*)'$/, "$1") : box ? known(e.target).title : String(e.target || "");
    return Object.assign({}, e, { text: what + ": " + (e.ok === false ? "did not work, " + String(e.text || "") : WORDS[e.action]) });
  });
}
/* a folder of the apps folder with the name of a container or of its project belongs to that app */
function inUse(path, boxes) {
  const b = String(path || "").split("/").pop().toLowerCase();
  return !!b && boxes.some((c) => { const n = clean(c.name), p = clean(c.project); return n === b || p === b || n.startsWith(b + "-"); });
}
/* "2026-12-25 21:00" on a clock with that offset (seconds) -> the same moment on this laptop */
const two = (n) => String(n).padStart(2, "0");
function here(text, offset) {
  const m = /^(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d)/.exec(String(text || ""));
  if (!m || typeof offset !== "number") return String(text || "");
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]) - offset * 1000);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
/* the usual cron lines in words; anything else stays as it is */
function when(cron) {
  const f = String(cron || "").trim().split(/\s+/);
  if (f.length !== 5) return String(cron || "");
  const [m, h, dom, mon, dow] = f, n = (x) => /^\d{1,2}$/.test(x), at = () => two(h) + ":" + two(m);
  let x;
  if (mon !== "*") return cron;
  if (dom === "*" && dow === "*") {
    if ((x = /^\*\/(\d+)$/.exec(m)) && h === "*") return `Every ${x[1]} min`;
    if (n(m) && h === "*") return `Every hour at :${two(m)}`;
    if (n(m) && (x = /^\*\/(\d+)$/.exec(h))) return `Every ${x[1]} h`;
    if (n(m) && n(h)) return "Every day " + at();
    if (n(m) && /^\d{1,2}(,\d{1,2})+$/.test(h)) return "Every day " + h.split(",").map((q) => two(q) + ":" + two(m)).join(", ");
  }
  if (dom === "*" && /^[0-7]$/.test(dow) && n(m) && n(h)) return `Every ${DAYS[dow]} ${at()}`;
  if (n(dom) && dow === "*" && n(m) && n(h)) return `Day ${dom} of the month ${at()}`;
  return cron;
}
return { known, done, events, inUse, here, when, rows: ROWS };
})();
