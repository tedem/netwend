// Stand-in for the Rust backend when the UI runs in a plain browser
// (`npm run dev` without Tauri). It isn't part of a release build: api.ts
// loads it only while developing, and inside Tauri the real backend is
// always used. It answers as the real one does, refusals included.
//
// What can be tried from the browser's console, then reloading:
//   localStorage["netwend-mock-platform"] = "windows" or "linux"
//   localStorage["netwend-mock-warp"] = "0"          WARP isn't installed
//   localStorage["netwend-mock-release"] = "9.9.9"   a newer release is out
//   localStorage["netwend-mock-on-route"] = "Discord,Slack"
//   localStorage["netwend-mock-warnings"] = "1"      records that couldn't be read
//   localStorage["netwend-mock-left-over"] = "1"     settings couldn't be put back
//   localStorage["netwend-mock-fail"] = "start", "cancel", or "internet"
//                                                    what goes wrong
//   localStorage["netwend-mock-trouble"] = "home", "line", or "blocked"
//                                                    what Checkup finds
//   localStorage["netwend-mock-encryption"] = "on", "off", or "unavailable"
//                                                    DNS over HTTPS on Windows
//   localStorage["netwend-mock-outages"] = "none", "now", or "new"
// Shift+Escape plays the close button, Shift+Backspace a quit with apps
// open, Shift+Delete a quit that failed, Shift+Enter a network not followed.

import { version } from "../package.json";
import {
  CANCELED,
  type AppSettings,
  type Backend,
  type CommandError,
  type DnsState,
  type DohProvider,
  type EncryptedDnsState,
  type EngineState,
  type InstalledApp,
  type LoadSample,
  type OutageLog,
  type Platform,
  type Profile,
  type RunKind,
  type Snapshot,
  type TunnelSettings,
} from "./types";

/** Rejects as a failed command does. */
function refuse(message: string): never {
  const error: CommandError = { message };
  throw error;
}


function mockPlatform(): Platform {
  const chosen = localStorage.getItem("netwend-mock-platform");
  return chosen === "windows" || chosen === "linux" ? chosen : "macos";
}

const warpInstalled = () => localStorage.getItem("netwend-mock-warp") !== "0";

/** The trace or the load test asked to stop. */
let canceled: RunKind | null = null;

let profiles: Profile[] = [
  { name: "default", mode: "direct", route: "direct", apps: [] },
  { name: "no-tunnel", mode: "global", route: "no-tunnel", apps: [] },
  { name: "proxy", mode: "global", route: "direct", apps: [] },
  { name: "tunnel", mode: "global", route: "tunnel", apps: [] },
  { name: "tor", mode: "global", route: "tor", apps: [] },
  { name: "warp", mode: "global", route: "warp", apps: [] },
  {
    name: "apps",
    mode: "application",
    route: "warp",
    apps: [{ name: "Discord", executable: "/Applications/Discord.app", enabled: true }],
  },
];

const installed: InstalledApp[] = [
  { name: "Brave Browser", path: "/Applications/Brave Browser.app", proxyAware: true },
  { name: "Discord", path: "/Applications/Discord.app", proxyAware: true },
  { name: "Google Chrome", path: "/Applications/Google Chrome.app", proxyAware: true },
  { name: "Notion", path: "/Applications/Notion.app", proxyAware: true },
  { name: "Safari", path: "/Applications/Safari.app", proxyAware: false },
  { name: "Slack", path: "/Applications/Slack.app", proxyAware: true },
  { name: "Spotify", path: "/Applications/Spotify.app", proxyAware: true },
  { name: "Steam", path: "/Applications/Steam.app", proxyAware: false },
  { name: "Visual Studio Code", path: "/Applications/Visual Studio Code.app", proxyAware: true },
];

function rules(paths: string[]) {
  if (paths.length === 0) refuse("Choose at least one app");
  for (const path of paths) {
    if (!installed.some((app) => app.path === path)) refuse(`${path} isn't an app Netwend found on this computer`);
  }
  return paths.map((path) => ({
    name: path.split("/").pop()!.replace(/\.app$/, ""),
    executable: path,
    enabled: true,
  }));
}

let engine: EngineState = { state: "stopped" };
let stored = true;
let warpRegistered = false;
let tunnel: TunnelSettings = { provider: "warp", proxy: null, wireguard: false, wireguardAvailable: true };
/** The proxy the mock's Discord was last opened through; it starts open without one. */
let openedThrough: string | null | undefined = "none";

function snapshot(): Snapshot {
  return {
    platform: mockPlatform(),
    warnings: localStorage.getItem("netwend-mock-warnings")
      ? [
          "Netwend's record of this computer's proxy settings couldn't be read, so what they were before can't be put back. The proxies that pointed at Netwend Tunnel are off; check the rest in the system's proxy settings. The record is kept as ~/Library/Application Support/netwend/proxy-restore.json.unreadable",
        ]
      : [],
    ...(localStorage.getItem("netwend-mock-left-over") ? { leftOver: "Canceled; the proxy settings were not changed" } : {}),
    engine,
    adapter: "proxy",
    profiles,
    warpInstalled: warpInstalled(),
    warpBuiltin: true,
    warpRegistered,
    torAvailable: localStorage.getItem("netwend-mock-tor") !== "0",
    tunnelProvider: tunnel.provider,
    configPath: "~/Library/Application Support/netwend/config.toml",
    configExists: true,
    statePath: "~/Library/Application Support/netwend/state.json",
    version,
  };
}

function find(name: string): Profile {
  const profile = profiles.find((candidate) => candidate.name === name);
  return profile ?? refuse(`profile \`${name}\` doesn't exist`);
}

const noLatency = { port: 443, address: null, samplesMs: [], sent: 0, connected: 0, stats: null };

const MOCK_DOH: DohProvider[] = [
  { id: "cloudflare", name: "Cloudflare", url: "https://cloudflare-dns.com/dns-query", servers: ["1.1.1.1"], note: "Fast nearly everywhere; keeps no logs that identify you." },
  { id: "google", name: "Google", url: "https://dns.google/dns-query", servers: ["8.8.8.8"], note: "Widely reachable; Google keeps short-lived logs." },
  { id: "quad9", name: "Quad9", url: "https://dns.quad9.net/dns-query", servers: ["9.9.9.9"], note: "Blocks known malware domains; a Swiss nonprofit." },
  { id: "adguard", name: "AdGuard", url: "https://dns.adguard-dns.com/dns-query", servers: ["94.140.14.14"], note: "Blocks ads and trackers for every app." },
];
let mockEncrypted: EncryptedDnsState = { supported: true, installed: null, downloaded: null };

/** The outage log has something in it until it is deleted. */
let mockLog = true;

const DEFAULT_SETTINGS: AppSettings = { language: "system", theme: "system", onClose: "ask", openApp: "ask", askDns: false, checkUpdates: true, outageLog: false, sites: [] };

let updateProgress: ((percent: number | null) => void) | null = null;

function pause(ms: number) {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

const mockDns: DnsState = { supported: true, service: "Wi-Fi", servers: [], saved: null };

const mockEncryption = () => (localStorage.getItem("netwend-mock-encryption") ?? undefined) as DnsState["encryption"];

const MOCK_ENCRYPTABLE = ["1.1.1.1", "8.8.8.8", "9.9.9.9", "94.140.14.14"];

export const mockBackend: Backend = {
  snapshot: async () => snapshot(),
  start: async (name) => {
    const profile = find(name);
    if (profile.route !== "direct") await pause(1200);
    const fail = localStorage.getItem("netwend-mock-fail");
    if (fail === "start") refuse("Your WireGuard server didn't answer: no answer in time");
    if (fail === "cancel") refuse("Canceled; the proxy settings were not changed");
    const proxy =
      profile.route === "tunnel" || profile.route === "tor" || (profile.route === "warp" && profile.mode === "application" && !warpInstalled())
        ? "127.0.0.1:52100"
        : profile.mode === "application" && profile.route === "warp"
        ? "127.0.0.1:40000"
        : profile.mode !== "direct" && profile.route !== "warp"
          ? "127.0.0.1:8480"
          : undefined;
    engine = { state: "running", profile: profile.name, mode: profile.mode, ...(proxy ? { proxy } : {}) };
    return snapshot();
  },
  stop: async () => {
    engine = { state: "stopped" };
    return snapshot();
  },
  putBack: async () => {
    await pause(400);
    localStorage.removeItem("netwend-mock-left-over");
    return snapshot();
  },
  storedData: async () =>
    stored
      ? [
          { path: "~/Library/Application Support/netwend", bytes: 155_189_248 },
          { path: "~/Library/Caches/netwend", bytes: 15_728_640 },
        ]
      : [],
  removeData: async () => {
    await pause(500);
    localStorage.removeItem("netwend-settings");
    stored = false;
    engine = { state: "stopped" };
    return snapshot();
  },
  installedApps: async () => {
    await pause(250);
    return installed;
  },
  // The browser can't read the apps' files: Their first letters stand in.
  appIcon: async () => null,
  setApps: async (apps) => {
    await pause(200);
    const chosen: Profile = { name: "apps", mode: "application", route: "direct", ...profiles.find((profile) => profile.name === "apps"), apps: rules(apps) };
    profiles = [...profiles.filter((profile) => profile.name !== "apps"), chosen];
    return snapshot();
  },
  startApps: async (route) => {
    if (!profiles.some((profile) => profile.name === "apps")) refuse("Choose at least one app");
    profiles = profiles.map((profile) => (profile.name === "apps" ? { ...profile, route } : profile));
    return mockBackend.start("apps");
  },
  launchApp: async (executable, restart) => {
    await pause(400);
    if (engine.state !== "running") return refuse("Start a profile first");
    const app = find(engine.profile).apps.find((rule) => rule.executable === executable);
    if (!app) return refuse("This app isn't one of the chosen apps");
    const { name } = app;
    // In the mock, Discord starts out open without the route.
    if (name !== "Discord") return { name, ok: true, outcome: "opened", message: "" };
    if (openedThrough === engine.proxy) return { name, ok: true, outcome: "already-routed", message: "" };
    if (!restart) return { name, ok: false, outcome: "open-elsewhere", message: "" };
    openedThrough = engine.proxy;
    return { name, ok: true, outcome: "restarted", message: "" };
  },
  // In the mock, Discord stays open through whatever route opened it.
  appsLeftBehind: async () => {
    const routed = typeof openedThrough === "string" && openedThrough !== "none";
    return routed && (engine.state !== "running" || engine.proxy !== openedThrough) ? ["Discord"] : [];
  },
  restartAppsLeftBehind: async () => {
    await pause(400);
    const chosen = engine.state === "running" && find(engine.profile).apps.some((app) => app.name === "Discord");
    openedThrough = engine.state === "running" && chosen ? engine.proxy : "none";
    return [{ name: "Discord", ok: true, outcome: chosen ? "restarted" : "restarted-directly", message: "" }];
  },
  checkConnection: async (sites) => {
    await pause(900);
    const profile = engine.state === "running" ? find(engine.profile) : undefined;
    const viaProxy = engine.state === "running" && Boolean(engine.proxy);
    // In the mock, discord.com is blocked until something is on, and blocked.example without the tunnel.
    const blocked = (site: string) =>
      (site === "discord.com" && !profile) || (site === "blocked.example" && profile?.route !== "tunnel") || site.endsWith(".invalid");
    return {
      path: viaProxy ? "proxy" : "direct",
      targets: [
        localStorage.getItem("netwend-mock-fail") === "internet"
          ? { name: "Internet", host: "www.cloudflare.com", ok: false, ms: null, error: "No answer in time" }
          : { name: "Internet", host: "www.cloudflare.com", ok: true, ms: 61.3 + Math.random() * 8, error: null },
        ...sites.map((site) =>
          blocked(site)
            ? { name: site, host: site, ok: false, ms: null, error: "Connection was cut" }
            : { name: site, host: site, ok: true, ms: 84.2 + Math.random() * 20, error: null },
        ),
      ],
      warp: !warpInstalled()
        ? null
        : {
            installed: true,
            connected: profile?.route === "warp",
            status: profile?.route === "warp" ? "Connected" : "Disconnected",
            mode: profile?.route === "warp" ? "warp+doh" : "dot",
            turnedOnByNetwend: profile?.route === "warp",
          },
      checkedAt: Date.now(),
    };
  },
  testLatency: async (host) => {
    await pause(600);
    if (host.endsWith(".invalid")) {
      return { ...noLatency, host, error: "failed to lookup address information" };
    }
    const samplesMs = [24.1, 22.8, null, 31.4, 23.5];
    return {
      host,
      port: 443,
      address: "203.0.113.7",
      samplesMs,
      sent: 5,
      connected: 4,
      stats: { minMs: 22.8, avgMs: 25.45, maxMs: 31.4, jitterMs: 5.93 },
      error: "connection timed out",
    };
  },
  lookupDns: async (host) => {
    await pause(300);
    if (host.endsWith(".invalid")) {
      return { host, elapsedMs: 41.2, addresses: [], error: "failed to lookup address information" };
    }
    return { host, elapsedMs: 18.6, addresses: ["203.0.113.7", "2001:db8::7"], error: null };
  },
  dnsPresets: async () =>
    [
      { id: "cloudflare", name: "Cloudflare", servers: ["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111", "2606:4700:4700::1001"], note: "Fast, logs kept for 24 hours" },
      { id: "google", name: "Google", servers: ["8.8.8.8", "8.8.4.4", "2001:4860:4860::8888", "2001:4860:4860::8844"], note: "Widely used" },
      { id: "quad9", name: "Quad9", servers: ["9.9.9.9", "149.112.112.112", "2620:fe::fe", "2620:fe::9"], note: "Blocks known malicious domains" },
      { id: "adguard", name: "AdGuard", servers: ["94.140.14.14", "94.140.15.15", "2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff"], note: "Blocks ads and trackers" },
    ].map((preset) => (localStorage.getItem("netwend-mock-windows-dns") ? preset : { ...preset, servers: preset.servers.slice(0, 2) })),
  // As on a Windows computer whose IPv4 servers alone were changed.
  dnsSettings: async () =>
    localStorage.getItem("netwend-mock-windows-dns")
      ? { ...mockDns, service: "Ethernet", servers: ["1.1.1.1", "1.0.0.1"], network: ["fe80::1"] }
      : mockEncryption()
        ? { ...mockDns, service: "Ethernet", servers: ["1.1.1.1", "1.0.0.1"], encryption: mockEncryption(), encryptable: MOCK_ENCRYPTABLE }
        : { ...mockDns },
  setDns: async (servers, encrypt) => {
    await pause(700);
    mockDns.saved ??= { service: mockDns.service!, servers: [...mockDns.servers] };
    mockDns.servers = [...servers];
    return mockEncryption() === "on" || mockEncryption() === "off"
      ? { ...mockDns, service: "Ethernet", encryption: encrypt ? "on" : "off", encryptable: MOCK_ENCRYPTABLE }
      : { ...mockDns };
  },
  setTrayState: async () => undefined,
  setMenus: async () => undefined,
  onTrayAction: async () => () => undefined,
  showWindow: async () => undefined,
  settings: async () => {
    try {
      return { ...DEFAULT_SETTINGS, ...JSON.parse(localStorage.getItem("netwend-settings") ?? "{}") };
    } catch {
      return { ...DEFAULT_SETTINGS };
    }
  },
  setSettings: async (settings) => {
    localStorage.setItem("netwend-settings", JSON.stringify(settings));
    return settings;
  },
  // A newer release can be tried with localStorage "netwend-mock-release" = "0.2.0".
  releaseInfo: async () => {
    await pause(600);
    const latest = localStorage.getItem("netwend-mock-release");
    return {
      current: version,
      latest,
      newer: latest !== null && latest !== version,
      url: latest ? `https://example.com/releases/v${latest}` : null,
    };
  },
  // Plays the download, then fails: A browser tab has nothing to replace.
  installUpdate: async () => {
    for (let percent = 0; percent <= 100; percent += 10) {
      updateProgress?.(percent);
      await pause(150);
    }
    return refuse("a browser preview can't be updated");
  },
  onUpdateProgress: async (handler) => {
    updateProgress = handler;
    return () => {
      updateProgress = null;
    };
  },
  appsOnRoute: async () => (localStorage.getItem("netwend-mock-on-route") ?? "").split(",").filter(Boolean),
  openRelease: async (url) => void window.open(url, "_blank", "noopener"),
  openWebsite: async () => undefined,
  registerWarp: async () => {
    await pause(800);
    warpRegistered = true;
    return snapshot();
  },
  openWarpTerms: async () => void window.open("https://www.cloudflare.com/application/terms/", "_blank", "noopener"),
  tunnelSettings: async () => ({ ...tunnel }),
  setTunnel: async (provider, proxy, wireguard) => {
    await pause(300);
    if (proxy && !/^(\[[0-9a-f:]+\]|[^\s:/@]+):\d{1,5}$/i.test(proxy.server)) {
      refuse(`The proxy server \`${proxy.server}\` needs a port, as in host:1080`);
    }
    if (wireguard?.trim()) {
      if (!/\[Interface\]/i.test(wireguard) || !/\[Peer\]/i.test(wireguard)) refuse("A WireGuard configuration has an [Interface] and a [Peer] section");
      tunnel = { ...tunnel, wireguard: true };
    }
    const kept = proxy ?? tunnel.proxy;
    if (provider === "proxy" && !kept) refuse("Enter your proxy's server first");
    if (provider === "wireguard" && !tunnel.wireguard) refuse("Paste your WireGuard configuration first");
    tunnel = { ...tunnel, provider, proxy: kept };
    return { ...tunnel };
  },
  removeWireguard: async () => {
    tunnel = { ...tunnel, wireguard: false, provider: tunnel.provider === "wireguard" ? "warp" : tunnel.provider };
    return { ...tunnel };
  },
  systemLanguage: async () => (navigator.language.toLowerCase().startsWith("tr") ? "tr" : "en"),
  autostart: async () => localStorage.getItem("netwend-autostart") === "1",
  setAutostart: async (enabled) => {
    localStorage.setItem("netwend-autostart", enabled ? "1" : "0");
    return enabled;
  },
  closeWindow: async () => undefined,
  // A browser tab has no close button to hear; Shift+Escape plays one here.
  onCloseRequested: async (handler) => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && event.shiftKey) handler();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  },
  // A browser tab isn't quit; Shift+Backspace plays a quit with Discord open.
  onQuitRequested: async (handler) => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Backspace" && event.shiftKey) handler(["Discord"]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  },
  // Shift+Delete plays a quit held back because the settings couldn't be put back.
  onQuitFailed: async (handler) => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Delete" && event.shiftKey) handler("The system's proxy settings couldn't be changed");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  },
  quit: async () => undefined,
  cancelQuit: async () => undefined,
  // A browser tab moves to no other network; Shift+Enter plays a refusal.
  onNetworkNotFollowed: async (handler) => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Enter" && event.shiftKey) handler();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  },
  encryptedDns: async () => ({ ...mockEncrypted, supported: !localStorage.getItem("netwend-mock-platform") }),
  installEncryptedDns: async (provider) => {
    await pause(600);
    // The mock plays the user approving it in System Settings.
    mockEncrypted = { supported: true, installed: provider, downloaded: null };
    return { ...mockEncrypted };
  },
  removeEncryptedDns: async () => {
    await pause(600);
    mockEncrypted = { supported: true, installed: null, downloaded: null };
    return { ...mockEncrypted };
  },
  dohProviders: async () => MOCK_DOH,
  testDoh: async (name) => {
    await pause(900);
    return MOCK_DOH.map((provider, index) => ({
      id: provider.id,
      name: provider.name,
      url: provider.url,
      ms: [42, 55, 61, 78][index],
      addresses: name.endsWith(".invalid") ? [] : ["203.0.113.14", "203.0.113.15"],
      error: null,
    }));
  },
  cancelRun: async (kind) => {
    canceled = kind;
  },
  loadTest: async (onSample) => {
    canceled = null;
    const none = (phase: LoadSample["phase"]) => ({ phase, medianMs: null, mbps: null });
    const phases: [LoadSample["phase"], number, number][] = [
      ["idle", 16, 18],
      ["download", 36, 140],
      ["upload", 36, 420],
    ];
    let at = 0;
    for (const [phase, count, level] of phases) {
      for (let index = 0; index < count; index++) {
        await pause(60);
        if (canceled === "load") {
          return { idle: none("idle"), download: none("download"), upload: none("upload"), addedMs: null, grade: null, rpm: null, error: CANCELED };
        }
        at += 250;
        const ramp = phase === "idle" ? 1 : Math.min(1, index / 10);
        const ms = 18 + (level - 18) * ramp + Math.random() * level * 0.15;
        onSample({ phase, atMs: at, ms: Math.random() < 0.02 ? null : ms });
      }
    }
    const result = (phase: LoadSample["phase"], median: number, mbps: number | null) => ({ phase, medianMs: median, mbps });
    return {
      idle: result("idle", 19, null),
      download: result("download", 148, 45),
      upload: result("upload", 431, 21),
      addedMs: 412,
      grade: "F",
      rpm: 139,
      error: null,
    };
  },
  networkInfo: async () => {
    await pause(500);
    return {
      network: {
        supported: true,
        interface: { name: "en1", kind: "Wi-Fi", mtu: 1500, ipv4: "192.168.1.127", prefix: 24, ipv6: true },
        gateway: "192.168.1.1",
        dhcp: { server: "192.168.1.1", leaseSeconds: 86400 },
        dns: ["127.0.2.2", "127.0.2.3"],
        internetVia: engine.state === "running" && find(engine.profile).route === "warp" ? "utun6" : "en1",
        tunnels: [{ name: "utun6", address: "172.16.0.2", mtu: 1280 }],
        error: null,
      },
      router: { host: "192.168.1.1", sent: 5, received: 5, samplesMs: [2.1, 3.0, 2.6, 6.2, 3.1], stats: { minMs: 2.1, avgMs: 3.4, maxMs: 6.2, jitterMs: 1.1 }, error: null },
    };
  },
  ping: async (host) => {
    await pause(1500);
    const trouble = localStorage.getItem("netwend-mock-trouble");
    const home = trouble === "home" ? [48, 21, 118, 86, 30, 104, 12, 91, 64, 88] : [3.1, 2.4, 4.8, 2.9, 3.6, 2.2, 5.1, 3.3, 2.7, 3.0];
    const further = host === "192.168.1.1" ? 0 : host === "10.20.0.1" ? 8 : 15;
    const late = trouble === "line" && further > 0 ? 95 : 0;
    const samplesMs = trouble === "blocked" && further === 0 ? [] : home.map((ms, index) => ms + further + late + ((index * 7) % 5) * 0.6);
    return {
      host,
      sent: 10,
      received: samplesMs.length,
      samplesMs,
      stats: null,
      error: samplesMs.length ? null : "No route to host. If this is your router, macOS may be keeping Netwend off the local network: allow it in System Settings, Privacy & Security, Local Network.",
    };
  },
  outageLog: async () => {
    if (!mockLog) return { watched: [], outages: [], ongoing: false, look: null };
    const midnight = new Date().setHours(0, 0, 0, 0);
    const at = (daysAgo: number, hour: number) => new Date(midnight).setDate(new Date(midnight).getDate() - daysAgo) + hour * 3_600_000;
    const wanted = localStorage.getItem("netwend-mock-outages");
    const now = Date.now();
    if (wanted === "new") return { watched: [{ from: now - 180_000, to: now }], outages: [], ongoing: false, look: { at: now, found: "answer", ms: 14 } };
    const cut = (span: { from: number; to: number }) => ({ from: span.from, to: Math.min(span.to, now) });
    const watched = [
      { from: at(18, 9), to: at(18, 23) },
      { from: at(6, 8.6), to: at(6, 23.4) },
      { from: at(5, 8.2), to: at(5, 23.7) },
      { from: at(4, 9.1), to: at(3, 0) },
      { from: at(3, 10.4), to: at(3, 18.1) },
      { from: at(3, 19.6), to: at(2, 1.3) },
      { from: at(2, 10.9), to: at(1, 0) },
      { from: at(1, 8.4), to: at(0, 0.6) },
      { from: at(0, 0.9), to: now },
    ];
    const outages: OutageLog["outages"] = [{ from: at(18, 13), to: at(18, 13.05), cause: "wifi" }];
    if (wanted !== "none") {
      outages.push(
        { from: at(5, 20.24), to: at(5, 20.44), cause: "line" },
        { from: at(3, 14.08), to: at(3, 14.15), cause: "wifi" },
        { from: at(2, 21.52), to: at(2, 21.6), cause: "line" },
        { from: at(1, 20.8), to: at(1, 20.833), cause: "line" },
      );
    }
    if (wanted === "now") outages.push({ from: now - 200_000, to: now, cause: "line" });
    return { watched: watched.map(cut).filter((span) => span.to > span.from), outages: outages.filter((outage) => outage.from < now), ongoing: wanted === "now", look: { at: now, found: wanted === "now" ? "silence" : "answer", ms: wanted === "now" ? null : 12 + Math.random() * 8 } };
  },
  clearOutageLog: async () => {
    mockLog = false;
  },
  openRouterPage: async () => {
    await pause(300);
  },
  publicInfo: async (through) => {
    await pause(700);
    if (through) return { ip: "198.51.100.24", country: "DE", colo: "FRA", warp: true, error: null };
    return { ip: "203.0.113.9", country: "TR", colo: "IST", warp: true, error: null };
  },
  pathMtu: async (host) => {
    await pause(1800);
    return { host, mtu: 1280, error: null };
  },
  checkPorts: async (_host, ports) => {
    await pause(900);
    return ports.map((port) =>
      port === 443 || port === 80
        ? { port, open: true, ms: 40 + (port % 17), error: null }
        : { port, open: false, ms: null, error: "No answer in time" },
    );
  },
  flushCaches: async (caches) => {
    await pause(600);
    return caches;
  },
  cookieBrowsers: async () => {
    await pause(250);
    if (snapshot().platform !== "macos") return [];
    return [
      { name: "Brave Browser", path: "/Applications/Brave Browser.app", way: "page" },
      { name: "Firefox", path: "/Applications/Firefox.app", way: "browser" },
      { name: "Google Chrome", path: "/Applications/Google Chrome.app", way: "page" },
      { name: "Safari", path: "/Applications/Safari.app", way: "guide" },
    ];
  },
  // In the mock, Firefox can't be opened.
  openCookiePage: async (path) => {
    await pause(400);
    if (path.includes("Firefox")) refuse("macOS couldn't open it");
  },
  restoreDns: async () => {
    await pause(500);
    if (mockDns.saved) mockDns.servers = mockDns.saved.servers;
    mockDns.saved = null;
    return {
      ...mockDns,
      warning: localStorage.getItem("netwend-mock-warnings")
        ? "Netwend's record of the DNS servers from before couldn't be read, so they can't be put back: Set them yourself, or choose Automatic"
        : null,
    };
  },
  compareResolvers: async () => {
    await pause(900);
    const answer = (name: string, ms: number, addresses = ["203.0.113.7", "203.0.113.8"]) => ({
      name,
      ms,
      addresses,
      rcode: 0,
      error: null,
    });
    const resolver = (name: string, address: string, system: boolean, times: number[], first?: string[]) => ({
      name,
      address,
      system,
      answers: ["www.wikipedia.org", "www.google.com", "cloudflare.com", "github.com", "www.microsoft.com"].map((host, index) =>
        answer(host, times[index], index === 0 && first ? first : undefined),
      ),
      medianMs: [...times].sort((a, b) => a - b)[2],
      answered: times.length,
    });
    return [
      resolver("This computer's resolver", "192.0.2.1", true, [4.1, 3.8, 2.9, 3.3, 5.2], ["198.51.100.9"]),
      resolver("Cloudflare", "1.1.1.1", false, [21.4, 19.8, 22.1, 18.9, 20.5]),
      resolver("Google", "8.8.8.8", false, [34.2, 31.1, 29.8, 33.0, 36.4]),
      resolver("Quad9", "9.9.9.9", false, [41.7, 44.2, 39.9, 40.3, 45.1]),
      {
        ...resolver("AdGuard", "94.140.14.14", false, [58.1, 61.3, 57.2, 59.9, 63.0]),
        answers: [
          { name: "www.wikipedia.org", ms: null, addresses: [], rcode: null, error: "No answer in time" },
          ...resolver("AdGuard", "94.140.14.14", false, [58.1, 61.3, 57.2, 59.9, 63.0]).answers.slice(1),
        ],
        answered: 4,
      },
    ];
  },
  traceRoute: async (host, onHop) => {
    const hops = [
      { ttl: 1, address: "192.168.1.1", samplesMs: [2.1, 1.8, 1.9] },
      { ttl: 2, address: "10.20.0.1", samplesMs: [8.4, 7.9, 9.2] },
      { ttl: 3, address: null, samplesMs: [null, null, null] },
      { ttl: 4, address: "198.51.100.33", samplesMs: [14.2, 13.8, 31.0] },
      { ttl: 5, address: "198.51.100.90", samplesMs: [48.6, 47.9, 49.3] },
      { ttl: 6, address: "203.0.113.20", samplesMs: [52.4, 51.1, null] },
      { ttl: 7, address: "203.0.113.7", samplesMs: [51.8, 50.9, 52.2] },
    ];
    canceled = null;
    const seen: typeof hops = [];
    for (const hop of hops) {
      await pause(450);
      if (canceled === "route") return { host, address: "203.0.113.7", hops: seen, reached: false, gaveUpAfterSilence: null, error: CANCELED };
      seen.push(hop);
      onHop(hop);
    }
    return { host, address: "203.0.113.7", hops, reached: true, gaveUpAfterSilence: null, error: null };
  },
  // Invented numbers for the browser preview only; the app measures for real.
  pulse: async () => {
    await pause(20);
    const second = Date.now() / 1000;
    const beat = (base: number) => ({
      ms: Math.random() < 0.02 ? null : base + Math.sin(second / 5) * 3 + Math.random() * 6 + (Math.random() < 0.08 ? 25 + Math.random() * 110 : 0),
    });
    const profile = engine.state === "running" ? find(engine.profile) : undefined;
    const whole = profile?.route === "warp" && profile.mode === "global";
    const tor = profile?.route === "tor";
    return { own: whole || tor ? null : beat(46), netwend: profile ? beat(tor ? 380 : 24) : null };
  },
  probe: async (host) => {
    const base = 18 + ([...host].reduce((sum, char) => sum + char.charCodeAt(0), 0) % 40);
    const wave = Math.sin(Date.now() / 7000) * 4;
    await pause(base / 2);
    if (host.endsWith(".invalid")) {
      return { host, address: null, ms: null, error: "failed to lookup address information" };
    }
    if (Math.random() < 0.03) {
      return { host, address: "203.0.113.7", ms: null, error: "connection timed out" };
    }
    const spike = Math.random() < 0.06 ? 30 + Math.random() * 40 : 0;
    return { host, address: "203.0.113.7", ms: base + wave + Math.random() * 6 + spike, error: null };
  },
};
