// Mirrors the Rust types in src-tauri/src/backend.rs and check.rs.

export type Mode = "direct" | "global" | "application";

/**
 * How a profile carries traffic: Netwend's local proxy ("direct"), Cloudflare
 * WARP ("warp"), or, through the system's proxy settings, Netwend Tunnel
 * ("tunnel"), the Tor network ("tor"), or that local proxy without a tunnel
 * ("no-tunnel").
 */
export type Route = "direct" | "warp" | "tunnel" | "tor" | "no-tunnel";

export type EngineState =
  | { state: "stopped" }
  | { state: "running"; profile: string; mode: Mode; proxy?: string };

export interface AppRule {
  name: string;
  executable: string;
  enabled: boolean;
}

export interface Profile {
  name: string;
  mode: Mode;
  route: Route;
  apps: AppRule[];
}

/** The system Netwend runs on, for wording and window layout. */
export type Platform = "macos" | "windows" | "linux";

export interface Snapshot {
  platform: Platform;
  engine: EngineState;
  adapter: string;
  profiles: Profile[];
  /** Whether Cloudflare WARP's client is installed, for WARP profiles. */
  warpInstalled: boolean;
  /** Whether Netwend's built-in WARP client is here: It carries profiles with chosen apps when the WARP app isn't installed. */
  warpBuiltin: boolean;
  /** Whether the built-in client has a WARP registration. */
  warpRegistered: boolean;
  /** Whether this build carries the client for the Tor network. */
  torAvailable: boolean;
  /** Where Netwend Tunnel goes out: Cloudflare's WARP network, or the user's own proxy or WireGuard server. */
  tunnelProvider: TunnelProvider;
  /**
   * What Netwend couldn't put back by itself at the last start or stop, in
   * sentences for the user. An older backend leaves it out.
   */
  warnings?: string[];
  /** Why settings an earlier route changed are still in place. Netwend tries again only when asked; see `putBack`. */
  leftOver?: string;
  configPath: string;
  configExists: boolean;
  statePath: string;
  version: string;
}

export type TunnelProvider = "warp" | "proxy" | "wireguard";

/** The user's own proxy. The server is `host:port`. */
export interface OwnProxy {
  scheme: "socks5" | "http";
  server: string;
  /** Left out by the backend when empty. */
  username?: string;
  password?: string;
}

/** Netwend Tunnel's way out, as Settings shows it. */
export interface TunnelSettings {
  provider: TunnelProvider;
  proxy: OwnProxy | null;
  /** A WireGuard configuration is kept. */
  wireguard: boolean;
  /** This build can connect to WireGuard. */
  wireguardAvailable: boolean;
}

/** What a failed command rejects with. */
export interface CommandError {
  message: string;
}

export interface LatencyReport {
  host: string;
  port: number;
  address: string | null;
  /** One entry per attempt, in order; null is a failed attempt. */
  samplesMs: (number | null)[];
  sent: number;
  connected: number;
  stats: { minMs: number; avgMs: number; maxMs: number; jitterMs: number } | null;
  error: string | null;
}

export interface DnsReport {
  host: string;
  elapsedMs: number;
  addresses: string[];
  error: string | null;
}

/** One of Netwend's folders on this computer. */
/** Where the trouble was: the provider's line, the Wi-Fi, a network on a cable, or nobody knows. */
export type OutageCause = "line" | "wifi" | "network" | "unknown";

/** Times are in milliseconds since 1970. */
export interface Outage {
  from: number;
  to: number;
  cause: OutageCause;
}

export interface OutageLog {
  /** When Netwend was looking, outages included, oldest first. */
  watched: { from: number; to: number }[];
  outages: Outage[];
  /** The last outage goes on. */
  ongoing: boolean;
  /** What the last look came to; null before the first one, and while the log is off. */
  look: { at: number; found: "answer" | "silence" | "nothing" | "hidden"; ms: number | null } | null;
}

export interface StoredFolder {
  path: string;
  bytes: number;
}

export interface WarpStatus {
  installed: boolean;
  connected: boolean;
  /** WARP's own word for its state, such as "Connected". */
  status: string;
  mode: string | null;
  /** Netwend turned WARP on and will put the previous settings back. */
  turnedOnByNetwend: boolean;
}

export interface TargetCheck {
  /** "Internet", or the site's host name. */
  name: string;
  host: string;
  ok: boolean;
  ms: number | null;
  error: string | null;
}

/** Real HTTPS requests, sent the way the running profile carries traffic. */
export interface ConnectionCheck {
  path: "direct" | "proxy";
  targets: TargetCheck[];
  warp: WarpStatus | null;
  /** Milliseconds since the Unix epoch. */
  checkedAt: number;
}

/** What was measured at one moment. A way that isn't there is null, and a time without an answer too. */
export interface Beats {
  /** Directly from this computer; null while WARP carries everything. */
  own: { ms: number | null } | null;
  /** The way Netwend connects; null while it doesn't. */
  netwend: { ms: number | null } | null;
}

/** An app on this computer the user can add to a profile. */
export interface InstalledApp {
  name: string;
  path: string;
  /** Built on Chromium or Electron, so it takes the proxy Netwend gives it. */
  proxyAware: boolean;
}

/** What happened when Netwend opened one of a profile's apps. */
export interface Launched {
  name: string;
  ok: boolean;
  outcome: "opened" | "restarted" | "restarted-directly" | "already-routed" | "open-elsewhere" | "missing" | "failed";
  /** The error, for `failed`. */
  message: string;
}

/** One timed connection to a host, for the live monitor. */
export interface Probe {
  host: string;
  address: string | null;
  /** Connection setup time; null when the attempt failed. */
  ms: number | null;
  error: string | null;
}

/** One router on the way to a host. */
export interface Hop {
  ttl: number;
  /** null when no router answered at this distance. */
  address: string | null;
  samplesMs: (number | null)[];
}

export interface TraceReport {
  host: string;
  address: string | null;
  hops: Hop[];
  reached: boolean;
  /** Cut short after this many silent hops in a row. */
  gaveUpAfterSilence: number | null;
  error: string | null;
}

export interface DnsAnswer {
  name: string;
  ms: number | null;
  addresses: string[];
  /** Success is 0, and 3 is "no such name". */
  rcode: number | null;
  error: string | null;
}

/** One resolver, asked directly for the same names as the others. */
export interface ResolverReport {
  name: string;
  address: string;
  /** The resolver this computer uses now. */
  system: boolean;
  answers: DnsAnswer[];
  medianMs: number | null;
  answered: number;
}

/** A public resolver offered as a one-click choice. */
export interface DnsPreset {
  id: string;
  name: string;
  /** On Windows the IPv6 ones too, after the IPv4 ones. */
  servers: string[];
  note: string;
}

/** What a network service had before Netwend first changed its DNS. */
export interface SavedDns {
  service: string;
  /** Empty: The servers came from the network. */
  servers: string[];
}

/** dns: names already looked up. neighbors: local devices' addresses (ARP). */
export type NetworkCache = "dns" | "neighbors";

/**
 * A browser whose cookies can be deleted. page: Netwend opens its page for
 * that. browser: Netwend opens the browser only. guide: Netwend says where to look.
 */
export interface CookieBrowser {
  name: string;
  path: string;
  way: "page" | "browser" | "guide";
}

export interface DnsState {
  supported: boolean;
  /** The network service the default route uses, such as "Wi-Fi". */
  service: string | null;
  /** Set by hand; empty when they come from the network. */
  servers: string[];
  /** Servers of the network that Windows asks next to those set by hand: It keeps the IPv4 and IPv6 ones apart. */
  network?: string[];
  /** The connection has no IPv6, so it takes IPv4 servers only. */
  ipv4Only?: boolean;
  /** Whether the servers are asked over HTTPS; Windows only, and missing when nothing is known of them. */
  encryption?: "on" | "off" | "unavailable";
  /** Windows only: the known servers for which `setDns` can turn HTTPS on or off. */
  encryptable?: string[];
  /** What Restore puts back, while a change of Netwend's is in place. */
  saved: SavedDns | null;
  /** What couldn't be put back, and why: a sentence for the user on each line. */
  warning?: string | null;
}

/** A line of the menu behind Netwend's icon in the menu bar or notification area. */
export type TrayMenuItem =
  | { kind: "action"; id: string; label: string; enabled: boolean; /** 36 by 36 pixels, as red, green, blue, and alpha. */ icon: number[] | null }
  | { kind: "choice"; id: string; label: string; enabled: boolean; checked: boolean }
  | { kind: "menu"; label: string; enabled: boolean; items: TrayMenuItem[] }
  | { kind: "line" };

export interface Backend {
  snapshot(): Promise<Snapshot>;
  start(profile: string): Promise<Snapshot>;
  stop(): Promise<Snapshot>;
  /** Tries once more to put back what an earlier route left behind. */
  putBack(): Promise<Snapshot>;
  /** Netwend's folders on this computer, with their sizes. */
  storedData(): Promise<StoredFolder[]>;
  /** Stops the engine and deletes every folder `storedData` lists. */
  removeData(): Promise<Snapshot>;
  /** Asks the wider internet, and `sites` by host name. */
  checkConnection(sites: string[]): Promise<ConnectionCheck>;
  /** How long one small request takes there and back right now. */
  pulse(): Promise<Beats>;
  installedApps(): Promise<InstalledApp[]>;
  /** The icon of the app at `path`, for an image's `src`; null when it has none. */
  appIcon(path: string): Promise<string | null>;
  /** Saves which apps are the chosen ones. */
  setApps(apps: string[]): Promise<Snapshot>;
  /** Connects the chosen apps on `route`. */
  startApps(route: Route): Promise<Snapshot>;
  /** Opens one of the running profile's apps through its route; with `restart`, one open some other way is quit and opened again. */
  launchApp(executable: string, restart: boolean): Promise<Launched>;
  /** The names of the apps still open through a route that has stopped; they can't connect until restarted. */
  appsLeftBehind(): Promise<string[]>;
  /** Quits those apps and opens them again: through the route that runs now if it is for them, else with no proxy. */
  restartAppsLeftBehind(): Promise<Launched[]>;
  testLatency(host: string): Promise<LatencyReport>;
  lookupDns(host: string): Promise<DnsReport>;
  /** Times one TCP connection to port 443 of `host`. */
  probe(host: string): Promise<Probe>;
  compareResolvers(): Promise<ResolverReport[]>;
  /** Traces the route to `host`; `onHop` hears each hop as it comes in. After `cancelRun("route")` it resolves with the hops so far and the error "Canceled". */
  traceRoute(host: string, onHop: (hop: Hop) => void): Promise<TraceReport>;
  dnsPresets(): Promise<DnsPreset[]>;
  dnsSettings(): Promise<DnsState>;
  /** Sets this computer's DNS servers; an empty list means the network's own. On Windows, `encrypt` says whether they are asked over HTTPS. */
  setDns(servers: string[], encrypt: boolean): Promise<DnsState>;
  restoreDns(): Promise<DnsState>;
  /** Clears network caches; returns the ones cleared. The system may ask for a password. */
  flushCaches(caches: NetworkCache[]): Promise<NetworkCache[]>;
  /** The browsers whose cookies can be deleted; empty where Netwend can't help with that. */
  cookieBrowsers(): Promise<CookieBrowser[]>;
  /** Opens the browser at `path` where its cookies are deleted. */
  openCookiePage(path: string): Promise<void>;
  /** The connection in use, and the router's ping times. */
  networkInfo(): Promise<NetworkReport>;
  /** The outages of the last 30 days, and when Netwend was looking. */
  outageLog(): Promise<OutageLog>;
  clearOutageLog(): Promise<void>;
  /** Pings `host` ten times. */
  ping(host: string): Promise<PingReport>;
  /** Opens the page where the router is set up in the default browser. */
  openRouterPage(): Promise<void>;
  /** The address Cloudflare sees: of this computer's own connection or, with `through`, of what goes through the running route's proxy. */
  publicInfo(through: boolean): Promise<PublicInfo>;
  /** The largest packet that reaches `host` without being split. */
  pathMtu(host: string): Promise<MtuReport>;
  /** Tries a TCP connection to each port of `host`. */
  checkPorts(host: string, ports: number[]): Promise<PortResult[]>;
  /** Whether Netwend's encrypted DNS profile is installed (macOS). */
  encryptedDns(): Promise<EncryptedDnsState>;
  /** Writes the profile for a provider and opens it for approval in System Settings. */
  installEncryptedDns(provider: string): Promise<EncryptedDnsState>;
  /** Removes Netwend's profile; the system asks for a password. */
  removeEncryptedDns(): Promise<EncryptedDnsState>;
  dohProviders(): Promise<DohProvider[]>;
  /** Asks each provider for `name` over HTTPS. */
  testDoh(name: string): Promise<DohResult[]>;
  /** Latency while idle, then while downloading and uploading; `onSample` hears each sample. After `cancelRun("load")` it resolves with what was measured and the error "Canceled". */
  loadTest(onSample: (sample: LoadSample) => void): Promise<LoadReport>;
  /** Stops the trace or the load test that is running; the pending call then resolves. */
  cancelRun(kind: RunKind): Promise<void>;
  /** The app's own preferences. */
  settings(): Promise<AppSettings>;
  setSettings(settings: AppSettings): Promise<AppSettings>;
  /** The installed version and the newest one published on GitHub. */
  releaseInfo(): Promise<ReleaseInfo>;
  /** Downloads the latest release, puts it in place of this one and opens it. Comes back only on a failure. */
  installUpdate(): Promise<void>;
  /** How much of the update has arrived, 0 to 100; null when its size isn't known. */
  onUpdateProgress(handler: (percent: number | null) => void): Promise<() => void>;
  /** The names of the apps open through the running route. */
  appsOnRoute(): Promise<string[]>;
  /** Opens a release page of Netwend's repository. */
  openRelease(url: string): Promise<void>;
  /** Opens the maker's website in the default browser. */
  openWebsite(): Promise<void>;
  /** Registers the built-in WARP client with Cloudflare. Call only after the user agreed to Cloudflare's terms. */
  registerWarp(): Promise<Snapshot>;
  /** Opens Cloudflare's terms, which registering accepts. */
  openWarpTerms(): Promise<void>;
  /** Where Netwend Tunnel goes out. */
  tunnelSettings(): Promise<TunnelSettings>;
  /** Chooses the way out; a proxy or a WireGuard configuration given replaces the kept one. */
  setTunnel(provider: TunnelProvider, proxy: OwnProxy | null, wireguard: string | null): Promise<TunnelSettings>;
  /** Forgets the WireGuard configuration, going back to WARP if it was the way out. */
  removeWireguard(): Promise<TunnelSettings>;
  /** The system's language as the app uses it. */
  systemLanguage(): Promise<"en" | "tr">;
  /** Whether the system opens Netwend at login. */
  autostart(): Promise<boolean>;
  setAutostart(enabled: boolean): Promise<boolean>;
  /** Answers the close question: quit, or keep running in the menu bar. */
  closeWindow(quit: boolean): Promise<void>;
  /** Hears the close button while the settings say to ask. */
  onCloseRequested(handler: () => void): Promise<() => void>;
  /** Hears a quit held back by apps open through the running route, with their names. */
  onQuitRequested(handler: (apps: string[]) => void): Promise<() => void>;
  /** Hears that a quit was held back because the system's settings couldn't be put back, with the error. Quitting again goes through. */
  onQuitFailed(handler: (message: string) => void): Promise<() => void>;
  /** Quits Netwend; with `restart`, first restarts those apps with no proxy. */
  quit(restart: boolean): Promise<void>;
  /** Says the quit question was dismissed, so the next quit asks again. */
  cancelQuit(): Promise<void>;
  /** Hears that a route over the system proxy couldn't be turned on for the network this computer moved to. */
  onNetworkNotFollowed(handler: () => void): Promise<() => void>;
  /** Shows in the menu bar or notification area whether a connection is up. */
  setTrayState(connected: boolean, status: string): Promise<void>;
  /** Puts `connection` in the icon's menu and in the menu bar's of that name, and `more` only in the icon's. */
  setMenus(connection: TrayMenuItem[], more: TrayMenuItem[]): Promise<void>;
  /** Hears the `id` of what was chosen among them. */
  onTrayAction(handler: (id: string) => void): Promise<() => void>;
  /** Brings the window to the front, from the icon too. */
  showWindow(): Promise<void>;
}

export type NetInterface = {
  name: string;
  kind: string;
  mtu: number | null;
  ipv4: string | null;
  prefix: number | null;
  ipv6: boolean;
};

export type NetworkInfo = {
  supported: boolean;
  interface: NetInterface | null;
  gateway: string | null;
  dhcp: { server: string | null; leaseSeconds: number | null } | null;
  dns: string[];
  internetVia: string | null;
  tunnels: { name: string; address: string | null; mtu: number | null }[];
  error: string | null;
};

export type PingReport = {
  host: string;
  sent: number;
  received: number;
  /** The time of each reply, in order. */
  samplesMs: number[];
  stats: { minMs: number; avgMs: number; maxMs: number; jitterMs: number } | null;
  error: string | null;
};

export type NetworkReport = { network: NetworkInfo; router: PingReport | null };

export type PublicInfo = {
  ip: string | null;
  country: string | null;
  colo: string | null;
  warp: boolean | null;
  error: string | null;
};

export type MtuReport = { host: string; mtu: number | null; error: string | null };

export type PortResult = { port: number; open: boolean; ms: number | null; error: string | null };

export type DohProvider = { id: string; name: string; url: string; servers: string[]; note: string };

export type EncryptedDnsState = { supported: boolean; installed: string | null; downloaded: string | null };

export type DohResult = { id: string; name: string; url: string; ms: number | null; addresses: string[]; error: string | null };

export type LoadPhase = "idle" | "download" | "upload";

export type LoadSample = { phase: LoadPhase; atMs: number; ms: number | null };

export type LoadPhaseResult = {
  phase: LoadPhase;
  medianMs: number | null;
  mbps: number | null;
};

/** The two measurements that run long and can be canceled. */
export type RunKind = "route" | "load";

/** What a canceled trace or load test reports as its error. */
export const CANCELED = "Canceled";

export type LoadReport = {
  idle: LoadPhaseResult;
  download: LoadPhaseResult;
  upload: LoadPhaseResult;
  addedMs: number | null;
  grade: string | null;
  rpm: number | null;
  error: string | null;
};

export type Theme = "system" | "light" | "dark";
export type OnClose = "ask" | "tray" | "quit";
export type OpenApp = "ask" | "open" | "never";
/** What is known about Netwend's releases on GitHub. */
export type ReleaseInfo = {
  current: string;
  /** null when GitHub couldn't say (no release yet, offline). */
  latest: string | null;
  newer: boolean;
  url: string | null;
};

export type AppSettings = {
  /** "system" picks Turkish on a Turkish system and English otherwise. */
  language: "system" | "en" | "tr";
  theme: Theme;
  onClose: OnClose;
  /** Whether connecting a single chosen app opens it. */
  openApp: OpenApp;
  /** Whether to ask, once after installing, if the DNS servers should change. */
  askDns: boolean;
  /** Whether to ask GitHub now and then if a newer release is out. */
  checkUpdates: boolean;
  /** Whether Netwend looks at the connection all the time and keeps a log of its outages. */
  outageLog: boolean;
  /** The sites checked beside the wider internet, by host name. */
  sites: string[];
};
