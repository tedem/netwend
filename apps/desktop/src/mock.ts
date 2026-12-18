// Stand-in for the Rust backend when the UI runs in a plain browser
// (`npm run dev` without Tauri, and UI tests). Nothing here ships in the app's
// behavior: inside Tauri the real backend is always used.

import { version } from "../package.json";
import type { AppSettings, Backend, DohProvider, EncryptedDnsState, LoadSample, CommandError, DnsState, EngineState, InstalledApp, Launched, Profile, Snapshot, TunnelSettings } from "./types";

let profiles: Profile[] = [
  { name: "default", mode: "direct", route: "direct", apps: [] },
  { name: "proxy", mode: "global", route: "direct", apps: [] },
  { name: "tunnel", mode: "global", route: "tunnel", apps: [] },
  { name: "warp", mode: "global", route: "warp", apps: [] },
  {
    name: "discord-warp",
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
  if (paths.length === 0) {
    const error: CommandError = { code: 4, message: "Choose at least one app" };
    throw error;
  }
  return paths.map((path) => ({
    name: path.split("/").pop()!.replace(/\.app$/, ""),
    executable: path,
    enabled: true,
  }));
}

let engine: EngineState = { state: "stopped" };
let stored = true;
let activeProfile = "default";
let warpRegistered = false;
let tunnel: TunnelSettings = { provider: "warp", proxy: null, wireguard: false, wireguardAvailable: true };
/** The proxy the mock's Discord was last opened through; it starts open without one. */
let openedThrough: string | null | undefined = "none";

function snapshot(): Snapshot {
  return {
    engine,
    adapter: "proxy",
    activeProfile,
    profiles,
    warpInstalled: true,
    warpBuiltin: true,
    warpRegistered,
    tunnelProvider: tunnel.provider,
    configPath: "~/Library/Application Support/netwend/config.toml",
    configExists: true,
    statePath: "~/Library/Application Support/netwend/state.json",
    version,
  };
}

function find(name: string): Profile {
  const profile = profiles.find((candidate) => candidate.name === name);
  if (!profile) {
    const error: CommandError = { code: 5, message: `profile \`${name}\` does not exist` };
    throw error;
  }
  return profile;
}

const noLatency = { port: 443, address: null, samplesMs: [], sent: 0, connected: 0, stats: null };

const MOCK_DOH: DohProvider[] = [
  { id: "cloudflare", name: "Cloudflare", url: "https://cloudflare-dns.com/dns-query", servers: ["1.1.1.1"], note: "Fast nearly everywhere; keeps no logs that identify you." },
  { id: "google", name: "Google", url: "https://dns.google/dns-query", servers: ["8.8.8.8"], note: "Widely reachable; Google keeps short-lived logs." },
  { id: "quad9", name: "Quad9", url: "https://dns.quad9.net/dns-query", servers: ["9.9.9.9"], note: "Blocks known malware domains; a Swiss non-profit." },
  { id: "adguard", name: "AdGuard", url: "https://dns.adguard-dns.com/dns-query", servers: ["94.140.14.14"], note: "Blocks ads and trackers for every app." },
];
let mockEncrypted: EncryptedDnsState = { supported: true, installed: null, downloaded: null };

const DEFAULT_SETTINGS: AppSettings = { language: "system", theme: "system", grain: "window", grainStrength: 20, onClose: "ask", checkUpdates: true };

let updateProgress: ((percent: number | null) => void) | null = null;

function pause(ms: number) {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

const mockDns: DnsState = { supported: true, service: "Wi-Fi", servers: [], saved: null };

export const mockBackend: Backend = {
  snapshot: async () => snapshot(),
  start: async (name) => {
    const profile = find(name);
    if (profile.mode === "rule-based") {
      const error: CommandError = { code: 8, message: "rule-based mode is not available yet" };
      throw error;
    }
    if (profile.route !== "direct") await pause(1200);
    const proxy =
      profile.route === "tunnel"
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
  useProfile: async (name) => {
    activeProfile = find(name).name;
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
    stored = false;
    engine = { state: "stopped" };
    activeProfile = "default";
    return snapshot();
  },
  installedApps: async () => {
    await pause(250);
    return installed;
  },
  createProfile: async (name, route, apps) => {
    await pause(200);
    if (!/^[a-z0-9-]{1,32}$/.test(name)) {
      const error: CommandError = { code: 4, message: "Use lowercase letters, digits and dashes for the name, up to 32" };
      throw error;
    }
    if (profiles.some((profile) => profile.name === name)) {
      const error: CommandError = { code: 4, message: `A profile named ${name} already exists` };
      throw error;
    }
    profiles = [...profiles, { name, mode: "application", route, apps: rules(apps) }];
    return snapshot();
  },
  setProfileApps: async (name, apps) => {
    const next = rules(apps);
    profiles = profiles.map((profile) => (profile.name === name ? { ...profile, apps: next } : profile));
    return snapshot();
  },
  deleteProfile: async (name) => {
    profiles = profiles.filter((profile) => profile.name !== name);
    if (activeProfile === name) activeProfile = "default";
    return snapshot();
  },
  launchApps: async (restart = false) => {
    await pause(400);
    if (engine.state !== "running") return [];
    const proxy = engine.proxy;
    // In the mock, Discord starts out open without the route.
    return find(engine.profile).apps.map((app): Launched => {
      if (app.name !== "Discord" || openedThrough === proxy) {
        if (app.name === "Discord") openedThrough = proxy;
        return { name: app.name, ok: true, outcome: app.name === "Discord" ? "already-routed" : "opened", message: "" };
      }
      if (!restart) return { name: app.name, ok: false, outcome: "open-elsewhere", message: "" };
      openedThrough = proxy;
      return { name: app.name, ok: true, outcome: "restarted", message: "" };
    });
  },
  // In the mock, Discord stays open through whatever route opened it.
  appsLeftBehind: async () => {
    const routed = typeof openedThrough === "string" && openedThrough !== "none";
    return routed && (engine.state !== "running" || engine.proxy !== openedThrough) ? ["Discord"] : [];
  },
  restartAppsDirectly: async () => {
    await pause(400);
    openedThrough = "none";
    return [{ name: "Discord", ok: true, outcome: "restarted", message: "" }];
  },
  checkConnection: async () => {
    await pause(900);
    const route = engine.state === "running" ? find(engine.profile).route : null;
    const viaProxy = engine.state === "running" && Boolean(engine.proxy);
    // In the mock, Discord is blocked unless a profile carries it.
    const discordOk = engine.state === "running" && engine.mode !== "direct";
    return {
      path: viaProxy ? "proxy" : "direct",
      targets: [
        {
          name: "Discord",
          host: "discord.com",
          ok: discordOk,
          ms: discordOk ? (route === "warp" ? 84.2 : 131.6) : null,
          error: discordOk ? null : "Connection was cut",
        },
        { name: "Internet", host: "www.cloudflare.com", ok: true, ms: 61.3, error: null },
      ],
      warp: {
        installed: true,
        connected: route === "warp",
        status: route === "warp" ? "Connected" : "Disconnected",
        mode: route === "warp" ? "warp+doh" : "dot",
        turnedOnByNetwend: route === "warp",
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
  dnsPresets: async () => [
    { id: "cloudflare", name: "Cloudflare", servers: ["1.1.1.1", "1.0.0.1"], note: "Fast, logs kept for 24 hours" },
    { id: "google", name: "Google", servers: ["8.8.8.8", "8.8.4.4"], note: "Widely used" },
    { id: "quad9", name: "Quad9", servers: ["9.9.9.9", "149.112.112.112"], note: "Blocks known malicious domains" },
    { id: "adguard", name: "AdGuard", servers: ["94.140.14.14", "94.140.15.15"], note: "Blocks ads and trackers" },
  ],
  dnsSettings: async () => ({ ...mockDns }),
  setDns: async (servers) => {
    await pause(700);
    mockDns.saved ??= { service: mockDns.service!, servers: [...mockDns.servers] };
    mockDns.servers = [...servers];
    return { ...mockDns };
  },
  setTrayState: async () => undefined,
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
      url: latest ? `https://github.com/tedem/netwend/releases/tag/v${latest}` : null,
    };
  },
  // Plays the download, then fails: a browser tab has nothing to replace.
  installUpdate: async () => {
    for (let percent = 0; percent <= 100; percent += 10) {
      updateProgress?.(percent);
      await pause(150);
    }
    throw "a browser preview cannot be updated";
  },
  onUpdateProgress: async (handler) => {
    updateProgress = handler;
    return () => {
      updateProgress = null;
    };
  },
  appsOnRoute: async () => (localStorage.getItem("netwend-mock-on-route") ?? "").split(",").filter(Boolean),
  openRelease: async (url) => void window.open(url, "_blank", "noopener"),
  openWebsite: async () => void window.open("https://tedem.dev", "_blank", "noopener"),
  registerWarp: async () => {
    await pause(800);
    warpRegistered = true;
    return snapshot();
  },
  openWarpTerms: async () => void window.open("https://www.cloudflare.com/application/terms/", "_blank", "noopener"),
  tunnelSettings: async () => ({ ...tunnel }),
  setTunnel: async (provider, proxy, wireguard) => {
    await pause(300);
    const refuse = (message: string): never => {
      const error: CommandError = { code: 4, message };
      throw error;
    };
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
  // A browser tab is not quit; Shift+Backspace plays a quit with Discord open.
  onQuitRequested: async (handler) => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Backspace" && event.shiftKey) handler(["Discord"]);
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
  encryptedDns: async () => ({ ...mockEncrypted }),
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
      addresses: name === "tedem.dev" ? ["162.159.135.232", "162.159.136.232"] : ["93.184.215.14"],
      error: null,
    }));
  },
  loadTest: async (onSample) => {
    const phases: [LoadSample["phase"], number, number][] = [
      ["idle", 16, 18],
      ["download", 36, 140],
      ["upload", 36, 420],
    ];
    let at = 0;
    for (const [phase, count, level] of phases) {
      for (let index = 0; index < count; index++) {
        await pause(60);
        at += 250;
        const ramp = phase === "idle" ? 1 : Math.min(1, index / 10);
        const ms = 18 + (level - 18) * ramp + Math.random() * level * 0.15;
        onSample({ phase, atMs: at, ms: Math.random() < 0.02 ? null : ms });
      }
    }
    const result = (phase: LoadSample["phase"], median: number, mbps: number | null) => ({
      phase,
      medianMs: median,
      p90Ms: median * 1.15,
      lost: 0,
      samples: 36,
      mbps,
    });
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
        internetVia: "utun6",
        tunnels: [{ name: "utun6", address: "172.16.0.2", mtu: 1280 }],
        error: null,
      },
      router: { host: "192.168.1.1", sent: 5, received: 5, stats: { minMs: 2.1, avgMs: 3.4, maxMs: 6.2, jitterMs: 1.1 }, error: null },
    };
  },
  publicInfo: async () => {
    await pause(700);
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
  restoreDns: async () => {
    await pause(500);
    if (mockDns.saved) mockDns.servers = mockDns.saved.servers;
    mockDns.saved = null;
    return { ...mockDns };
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
      answers: ["tedem.dev", "gateway.discord.gg", "www.google.com", "cloudflare.com", "github.com"].map((host, index) =>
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
          { name: "tedem.dev", ms: null, addresses: [], rcode: null, error: "No answer in time" },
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
    for (const hop of hops) {
      await pause(450);
      onHop(hop);
    }
    return { host, address: "203.0.113.7", hops, reached: true, gaveUpAfterSilence: null, error: null };
  },
  // Invented numbers for the browser preview only; the app measures for real.
  probe: async (host) => {
    const base = 18 + ([...host].reduce((sum, char) => sum + char.charCodeAt(0), 0) % 40);
    const wave = Math.sin(Date.now() / 7000) * 4;
    await pause(base / 2);
    if (host.endsWith(".invalid")) {
      return { host, address: null, ms: null, error: "failed to lookup address information", timedOut: false };
    }
    if (Math.random() < 0.03) {
      return { host, address: "203.0.113.7", ms: null, error: "connection timed out", timedOut: true };
    }
    const spike = Math.random() < 0.06 ? 30 + Math.random() * 40 : 0;
    return { host, address: "203.0.113.7", ms: base + wave + Math.random() * 6 + spike, error: null, timedOut: false };
  },
};
