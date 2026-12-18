import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  Backend,
  ConnectionCheck,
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
  Probe,
  ResolverReport,
  Snapshot,
  StoredFolder,
  TraceReport, ReleaseInfo, TunnelSettings } from "./types";

const tauriBackend: Backend = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  start: (profile) => invoke<Snapshot>("start", { profile }),
  stop: () => invoke<Snapshot>("stop"),
  useProfile: (name) => invoke<Snapshot>("use_profile", { name }),
  storedData: () => invoke<StoredFolder[]>("stored_data"),
  removeData: () => invoke<Snapshot>("remove_data"),
  checkConnection: () => invoke<ConnectionCheck>("check_connection"),
  installedApps: () => invoke<InstalledApp[]>("installed_apps"),
  createProfile: (name, route, apps) => invoke<Snapshot>("create_profile", { name, route, apps }),
  setProfileApps: (name, apps) => invoke<Snapshot>("set_profile_apps", { name, apps }),
  deleteProfile: (name) => invoke<Snapshot>("delete_profile", { name }),
  launchApps: (restart = false) => invoke<Launched[]>("launch_apps", { restart }),
  appsLeftBehind: () => invoke<string[]>("apps_left_behind"),
  restartAppsDirectly: () => invoke<Launched[]>("restart_apps_directly"),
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
  setDns: (servers) => invoke<DnsState>("set_dns", { servers }),
  restoreDns: () => invoke<DnsState>("restore_dns"),
  flushCaches: (caches) => invoke<NetworkCache[]>("flush_caches", { caches }),
  networkInfo: () => invoke<NetworkReport>("network_info"),
  publicInfo: () => invoke<PublicInfo>("public_info"),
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
  quit: (restart) => invoke<void>("quit", { restart }),
  cancelQuit: () => invoke<void>("cancel_quit"),
  onNetworkNotFollowed: (handler) => listen("network-not-followed", handler),
  setTrayState: (connected, status) => invoke<void>("set_tray_state", { connected, status }),
};

/** The real engine inside the app; an in-memory stand-in in a plain browser. */
export async function loadBackend(): Promise<Backend> {
  if (isTauri()) return tauriBackend;
  return (await import("./mock")).mockBackend;
}

export function errorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return String(error);
}
