import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  Beats,
  Backend,
  ConnectionCheck,
  CookieBrowser,
  DnsReport,
  InstalledApp,
  Launched,
  LatencyReport,
  AppSettings,
  DohProvider,
  DohResult,
  EncryptedDnsState,
  LoadReport,
  LoadSample,
  MtuReport,
  NetworkReport,
  PortResult,
  PublicInfo,
  DnsPreset,
  DnsState,
  NetworkCache,
  Hop,
  OutageLog,
  PingReport,
  Probe,
  ResolverReport,
  Snapshot,
  StoredFolder,
  TraceReport,
  ReleaseInfo,
  TunnelSettings,
} from "./types";

const tauriBackend: Backend = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  start: (profile) => invoke<Snapshot>("start", { profile }),
  stop: () => invoke<Snapshot>("stop"),
  putBack: () => invoke<Snapshot>("put_back"),
  storedData: () => invoke<StoredFolder[]>("stored_data"),
  removeData: () => invoke<Snapshot>("remove_data"),
  checkConnection: (sites) => invoke<ConnectionCheck>("check_connection", { sites }),
  pulse: () => invoke<Beats>("pulse"),
  installedApps: () => invoke<InstalledApp[]>("installed_apps"),
  appIcon: async (path) => {
    const bytes = new Uint8Array(await invoke<ArrayBuffer>("app_icon", { path }));
    if (bytes.length === 0) return null;
    // A data address, as the content security policy allows no others.
    let text = "";
    for (let at = 0; at < bytes.length; at += 0x8000) text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    return `data:image/${bytes[0] === 0x89 ? "png" : "x-icon"};base64,${btoa(text)}`;
  },
  setApps: (apps) => invoke<Snapshot>("set_apps", { apps }),
  startApps: (route) => invoke<Snapshot>("start_apps", { route }),
  launchApp: (executable, restart) => invoke<Launched>("launch_app", { executable, restart }),
  appsLeftBehind: () => invoke<string[]>("apps_left_behind"),
  restartAppsLeftBehind: () => invoke<Launched[]>("restart_apps_left_behind"),
  testLatency: (host) => invoke<LatencyReport>("test_latency", { host }),
  lookupDns: (host) => invoke<DnsReport>("lookup_dns", { host }),
  probe: (host) => invoke<Probe>("probe", { host }),
  compareResolvers: () => invoke<ResolverReport[]>("compare_resolvers"),
  traceRoute: (host, onHop) => {
    const channel = new Channel<Hop>();
    channel.onmessage = onHop;
    return invoke<TraceReport>("trace_route", { host, onHop: channel });
  },
  dnsPresets: () => invoke<DnsPreset[]>("dns_presets"),
  dnsSettings: () => invoke<DnsState>("dns_settings"),
  setDns: (servers, encrypt) => invoke<DnsState>("set_dns", { servers, encrypt }),
  restoreDns: () => invoke<DnsState>("restore_dns"),
  flushCaches: (caches) => invoke<NetworkCache[]>("flush_caches", { caches }),
  cookieBrowsers: () => invoke<CookieBrowser[]>("cookie_browsers"),
  openCookiePage: (path) => invoke<void>("open_cookie_page", { path }),
  networkInfo: () => invoke<NetworkReport>("network_info"),
  outageLog: () => invoke<OutageLog>("outage_log"),
  clearOutageLog: () => invoke<void>("clear_outage_log"),
  ping: (host) => invoke<PingReport>("ping", { host }),
  openRouterPage: () => invoke<void>("open_router_page"),
  publicInfo: (through) => invoke<PublicInfo>("public_info", { through }),
  pathMtu: (host) => invoke<MtuReport>("path_mtu", { host }),
  checkPorts: (host, ports) => invoke<PortResult[]>("check_ports", { host, ports }),
  encryptedDns: () => invoke<EncryptedDnsState>("encrypted_dns"),
  installEncryptedDns: (provider) => invoke<EncryptedDnsState>("install_encrypted_dns", { provider }),
  removeEncryptedDns: () => invoke<EncryptedDnsState>("remove_encrypted_dns"),
  dohProviders: () => invoke<DohProvider[]>("doh_providers"),
  testDoh: (name) => invoke<DohResult[]>("test_doh", { name }),
  loadTest: (onSample) => {
    const channel = new Channel<LoadSample>();
    channel.onmessage = onSample;
    return invoke<LoadReport>("load_test", { onSample: channel });
  },
  cancelRun: (kind) => invoke<void>("cancel_run", { kind }),
  settings: () => invoke<AppSettings>("settings"),
  setSettings: (settings) => invoke<AppSettings>("set_settings", { settings }),
  releaseInfo: () => invoke<ReleaseInfo>("release_info"),
  installUpdate: () => invoke<void>("install_update"),
  onUpdateProgress: (handler) => listen<{ percent: number | null }>("update-progress", (event) => handler(event.payload.percent)),
  appsOnRoute: () => invoke<string[]>("apps_on_route"),
  openRelease: (url) => invoke<void>("open_release", { url }),
  openWebsite: () => invoke<void>("open_website"),
  registerWarp: () => invoke<Snapshot>("register_warp"),
  openWarpTerms: () => invoke<void>("open_warp_terms"),
  tunnelSettings: () => invoke<TunnelSettings>("tunnel_settings"),
  setTunnel: (provider, proxy, wireguard) => invoke<TunnelSettings>("set_tunnel", { provider, proxy, wireguard }),
  removeWireguard: () => invoke<TunnelSettings>("remove_wireguard"),
  systemLanguage: () => invoke<"en" | "tr">("system_language"),
  autostart: () => invoke<boolean>("autostart"),
  setAutostart: (enabled) => invoke<boolean>("set_autostart", { enabled }),
  closeWindow: (quit) => invoke<void>("close_window", { quit }),
  onCloseRequested: (handler) => listen("close-requested", handler),
  onQuitRequested: (handler) => listen<string[]>("quit-requested", (event) => handler(event.payload)),
  onQuitFailed: (handler) => listen<string>("quit-failed", (event) => handler(event.payload)),
  quit: (restart) => invoke<void>("quit", { restart }),
  cancelQuit: () => invoke<void>("cancel_quit"),
  onNetworkNotFollowed: (handler) => listen("network-not-followed", handler),
  setTrayState: (connected, status) => invoke<void>("set_tray_state", { connected, status }),
  setMenus: (connection, more) => invoke<void>("set_menus", { connection, more }),
  onTrayAction: (handler) => listen<string>("tray-action", (event) => handler(event.payload)),
  showWindow: () => invoke<void>("show_window"),
};

/**
 * The real engine inside the app. In a plain browser while developing
 * (`npm run dev`), an in-memory stand-in; it isn't part of a release build.
 */
export async function loadBackend(): Promise<Backend> {
  if (isTauri()) return tauriBackend;
  if (import.meta.env.DEV) return (await import("./mock")).mockBackend;
  throw new Error("Netwend's window only works inside the Netwend app");
}

export function errorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return String(error);
}
