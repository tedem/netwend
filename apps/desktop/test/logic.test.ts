// The logic the screens stand on, apart from how they draw it.

import { afterEach, describe, expect, it } from "vitest";
import {
  advise,
  choiceOf,
  fromOldRoute,
  methodsOf,
  obstacle,
  readChoice,
  seenThrough,
  settle,
  usesTunnel,
  wholeProfile,
  type Choice,
} from "../src/connection";
import { nameList } from "../src/describe";
import { asksEncryption, canDecrypt, divergent, inUse, publicMedian, resolverKey, sameServers, serversOf } from "../src/dns";
import { bytes, list, ms, num, percent } from "../src/format";
import { fromBackend, plural, setLanguage, t } from "../src/i18n";
import { cleanHost, defaultHosts, hostProblem, quality, summarize, type Sample } from "../src/monitor";
import { ariaShortcut, setPlatform, shortcut } from "../src/platform";
import { add, judge, swing, typical } from "../src/pulse";
import { siteName } from "../src/sites";
import { status, trayText } from "../src/status";
import { connectionItems, moreItems, trayAction, type TrayItem } from "../src/tray";
import { delayStarts, verdict } from "../src/trace";
import { CANCELED, type ConnectionCheck, type Hop, type Profile, type ResolverReport, type Snapshot, type TraceReport } from "../src/types";
import { needsWarpTerms } from "../src/warp";

const direct: Profile = { name: "default", mode: "direct", route: "direct", apps: [] };
const warp: Profile = { name: "warp", mode: "global", route: "warp", apps: [] };
const tunnel: Profile = { name: "tunnel", mode: "global", route: "tunnel", apps: [] };
const tor: Profile = { name: "tor", mode: "global", route: "tor", apps: [] };
const noTunnel: Profile = { name: "no-tunnel", mode: "global", route: "no-tunnel", apps: [] };
const apps: Profile = {
  name: "apps",
  mode: "application",
  route: "warp",
  apps: [
    { name: "Slack", executable: "/Applications/Slack.app", enabled: true },
    { name: "Notion", executable: "/Applications/Notion.app", enabled: false },
  ],
};

function snapshot(change: Partial<Snapshot> = {}): Snapshot {
  return {
    platform: "macos",
    engine: { state: "stopped" },
    adapter: "proxy",
    profiles: [direct, warp, tunnel, tor, noTunnel, apps],
    warpInstalled: true,
    warpBuiltin: true,
    warpRegistered: true,
    torAvailable: true,
    tunnelProvider: "warp",
    configPath: "/config.toml",
    configExists: true,
    statePath: "/state.json",
    version: "1.0.0",
    ...change,
  };
}

const running = (profile: Profile, change: Partial<Snapshot> = {}) =>
  snapshot({ engine: { state: "running", profile: profile.name, mode: profile.mode }, ...change });

/** A check with the wider internet, and each site with whether it answered. */
function check(internet: boolean, sites: Record<string, boolean> = {}, warpConnected: boolean | null = null): ConnectionCheck {
  return {
    path: "direct",
    targets: [
      { name: "Internet", host: "www.cloudflare.com", ok: internet, ms: internet ? 60 : null, error: internet ? null : "No answer in time" },
      ...Object.entries(sites).map(([name, ok]) => ({ name, host: name, ok, ms: ok ? 80 : null, error: null })),
    ],
    warp:
      warpConnected === null
        ? null
        : { installed: true, connected: warpConnected, status: warpConnected ? "Connected" : "Disconnected", mode: "warp", turnedOnByNetwend: true },
    checkedAt: 0,
  };
}

afterEach(() => {
  setLanguage("en");
  setPlatform("macos");
});

describe("status", () => {
  it("is checking until the first check comes back", () => {
    expect(status(snapshot(), null, null).phase).toBe("checking");
  });

  it("says which way a pending change goes", () => {
    expect(status(snapshot(), null, { stopping: false }).title).toBe("Connecting");
    const stopping = status(running(warp), check(true, {}, true), { stopping: true });
    expect(stopping.phase).toBe("connecting");
    expect(stopping.title).toBe("Disconnecting");
  });

  it("is off with nothing running and the internet answering", () => {
    const off = status(snapshot(), check(true), null);
    expect(off).toMatchObject({ phase: "idle", title: "Netwend is off", route: null });
    expect(trayText(off)).toBe("Netwend is off");
  });

  it("doesn't say that all is well while an earlier route's settings are left", () => {
    const left = status(snapshot({ leftOver: "Canceled; the proxy settings were not changed" }), check(true), null);
    expect(left).toMatchObject({ phase: "error", title: "Netwend is off" });
  });

  it("says what is connected, and how", () => {
    const on = status(running(noTunnel), check(true), null);
    expect(on).toMatchObject({ phase: "connected", title: "Connected", route: "No tunnel, whole computer" });
    expect(trayText(on)).toBe("Connected: No tunnel, whole computer");
    expect(status(running(apps), check(true, {}, true), null).route).toBe("Cloudflare WARP, Slack");
    expect(status(running(apps, { warpInstalled: false }), check(true), null).route).toBe("Netwend Tunnel, Slack");
  });

  it("reports WARP when it should carry the traffic and isn't connected", () => {
    const off = status(running(warp), check(true, {}, false), null);
    expect(off.phase).toBe("error");
    expect(off.retry).toBe(true);
    expect(off.detail).toContain('"Disconnected"');
  });

  it("is an error when the wider internet doesn't answer, and only then", () => {
    expect(status(snapshot(), check(false), null)).toMatchObject({ phase: "error", detail: "The wider internet didn't answer. Check your network." });
    // With a route on, the user's own network isn't to blame yet.
    const silent = status(running(noTunnel), check(false), null);
    expect(silent).toMatchObject({ phase: "error", retry: true });
    expect(silent.detail).toContain("through Netwend");
    expect(status(running(noTunnel), check(true, { "example.com": false }), null).phase).toBe("connected");
  });
});

describe("the connection", () => {
  it("knows when websites see another address than the user's own", () => {
    expect(seenThrough(undefined)).toBeNull();
    expect(seenThrough(noTunnel)).toBeNull();
    expect(seenThrough(warp)).toBeNull();
    expect(seenThrough(tunnel)).toBe("tunnel");
    expect(seenThrough({ ...tunnel, route: "tor" })).toBe("tor");
    // Browsers aren't among the chosen apps' connections.
    expect(seenThrough({ ...apps, route: "tunnel" })).toBeNull();
  });

  const all = (method: Choice["method"]): Choice => ({ scope: "all", method });
  const some = (method: Choice["method"]): Choice => ({ scope: "apps", method });

  it("knows when a profile goes through Netwend Tunnel", () => {
    expect(usesTunnel(snapshot(), tunnel)).toBe(true);
    expect(usesTunnel(snapshot(), { ...apps, route: "tunnel" })).toBe(true);
    expect(usesTunnel(snapshot(), warp)).toBe(false);
    expect(usesTunnel(snapshot(), apps)).toBe(false);
    expect(usesTunnel(snapshot({ warpInstalled: false }), apps)).toBe(true);
    expect(usesTunnel(snapshot({ tunnelProvider: "proxy" }), apps)).toBe(true);
  });

  it("finds the answers a profile stands for, and the profile behind them", () => {
    expect(choiceOf(snapshot(), undefined)).toBeUndefined();
    expect(choiceOf(snapshot(), noTunnel)).toEqual(all("no-tunnel"));
    expect(choiceOf(snapshot(), warp)).toEqual(all("warp"));
    expect(choiceOf(snapshot(), { ...apps, route: "direct" })).toEqual(some("no-tunnel"));
    expect(choiceOf(snapshot({ warpInstalled: false }), apps)).toEqual(some("tunnel"));
    // Only a proxy, for apps set to it by hand.
    expect(choiceOf(snapshot(), { name: "proxy", mode: "global", route: "direct", apps: [] })).toBeUndefined();
    expect(wholeProfile(snapshot(), "tunnel")?.name).toBe("tunnel");
  });

  it("offers the WARP app only where it is installed", () => {
    expect(methodsOf(snapshot())).toContain("warp");
    expect(methodsOf(snapshot({ warpInstalled: false }))).toEqual(["no-tunnel", "tunnel", "tor"]);
  });

  it("says why something can't be connected", () => {
    expect(obstacle(snapshot(), all("warp"))).toBeNull();
    expect(obstacle(snapshot({ warpBuiltin: false }), all("tunnel"))).toContain("no Netwend Tunnel");
    expect(obstacle(snapshot({ warpBuiltin: false, tunnelProvider: "wireguard" }), all("tunnel"))).toBeNull();
    expect(obstacle(snapshot({ tunnelProvider: "proxy" }), some("warp"))).not.toBeNull();
    expect(obstacle(snapshot({ tunnelProvider: "proxy" }), all("warp"))).toBeNull();
    expect(obstacle(snapshot({ profiles: [direct] }), all("no-tunnel"))).not.toBeNull();
    expect(obstacle(snapshot({ profiles: [direct] }), some("no-tunnel"))).toBeNull();
  });

  it("falls back to what works here", () => {
    expect(settle(snapshot(), all("warp"))).toEqual(all("warp"));
    expect(settle(snapshot({ warpInstalled: false }), all("warp"))).toEqual(all("tunnel"));
    expect(settle(snapshot({ warpInstalled: false, warpBuiltin: false }), some("warp"))).toEqual(some("no-tunnel"));
  });

  it("never puts a way that shows the address in place of Tor", () => {
    const without = snapshot({ torAvailable: false });
    for (const choice of [all("tor"), some("tor")]) {
      expect(obstacle(snapshot(), choice)).toBeNull();
      expect(obstacle(without, choice)).toContain("no Tor");
      expect(settle(without, choice)).toEqual(choice);
    }
    // The way out chosen for Netwend Tunnel has no say in it.
    expect(choiceOf(snapshot({ tunnelProvider: "proxy" }), tor)).toEqual(all("tor"));
    expect(choiceOf(snapshot(), { ...apps, route: "tor" })).toEqual(some("tor"));
    expect(needsWarpTerms(snapshot({ warpRegistered: false }), all("tor"))).toBe(false);
    expect(status(running(tor), check(true), null)).toMatchObject({ route: "Tor, whole computer", detail: expect.stringContaining("still connect directly") });
  });

  it("judges a long way by its own usual time", () => {
    expect(judge(400, 380)).toBe("bad");
    expect(judge(400, 380, true)).toBe("good");
    expect(judge(900, 380, true)).toBe("slow");
    expect(judge(null, 380, true)).toBe("bad");
  });

  it("reads the choice it kept, and the route an earlier version kept", () => {
    expect(readChoice("apps tunnel")).toEqual(some("tunnel"));
    expect(readChoice("apps discord")).toBeUndefined();
    expect(readChoice(null)).toBeUndefined();
    expect(fromOldRoute(snapshot(), "proxy")).toEqual(all("tunnel"));
    expect(fromOldRoute(snapshot(), "no-tunnel")).toEqual(all("no-tunnel"));
    // Apps that went through the tunnel still do.
    expect(fromOldRoute(snapshot({ warpInstalled: false }), "discord")).toEqual(some("tunnel"));
    expect(fromOldRoute(snapshot({ profiles: [direct] }), "apps")).toEqual(some("no-tunnel"));
    expect(fromOldRoute(snapshot(), "off")).toBeUndefined();
  });

  it("asks for Cloudflare's terms only before the built-in client's first use", () => {
    const fresh = snapshot({ warpRegistered: false });
    expect(needsWarpTerms(fresh, all("tunnel"))).toBe(true);
    expect(needsWarpTerms(fresh, some("tunnel"))).toBe(true);
    expect(needsWarpTerms(fresh, all("warp"))).toBe(false);
    expect(needsWarpTerms(fresh, all("no-tunnel"))).toBe(false);
    expect(needsWarpTerms(snapshot(), all("tunnel"))).toBe(false);
    expect(needsWarpTerms({ ...fresh, tunnelProvider: "proxy" }, all("tunnel"))).toBe(false);
  });

  it("suggests a way to a site that doesn't answer, and only then", () => {
    const silent = check(true, { "example.com": false, "example.org": true });
    expect(advise(snapshot(), check(true, { "example.com": true }), undefined)).toBeNull();
    // Nothing answers: No method helps.
    expect(advise(snapshot(), check(false, { "example.com": false }), undefined)).toBeNull();
    const off = advise(snapshot(), silent, undefined);
    expect(off?.tunnel).toBe(false);
    expect(off?.text).toContain("example.com");
    expect(off?.text).not.toContain("example.org");
    expect(advise(running(noTunnel), silent, noTunnel)?.tunnel).toBe(true);
    expect(advise(running(noTunnel, { warpBuiltin: false }), silent, noTunnel)?.tunnel).toBe(false);
    expect(advise(running(tunnel), silent, tunnel)?.tunnel).toBe(false);
  });

  it("takes a site from an address, and nothing else", () => {
    expect(siteName(" Example.com ")).toBe("example.com");
    expect(siteName("https://example.com/path?q=1")).toBe("example.com");
    expect(siteName("example.com:8443")).toBe("example.com");
    expect(siteName("example")).toBeNull();
    expect(siteName("two words.com")).toBeNull();
    expect(siteName("")).toBeNull();
  });
});

describe("words", () => {
  it("lists names", () => {
    expect(nameList([])).toBe("");
    expect(nameList(["Discord"])).toBe("Discord");
    expect(nameList(["Discord", "Slack"])).toBe("Discord and Slack");
    expect(nameList(["Discord", "Slack", "Zoom", "Notion"])).toBe("Discord, Slack, and 2 more");
  });

  it("translates, and falls back to English", () => {
    expect(t("Connect")).toBe("Connect");
    setLanguage("tr");
    expect(t("Connect")).toBe("Bağlan");
    expect(t("Not a text of the app")).toBe("Not a text of the app");
    expect(t("{name} opened", { name: "Slack" })).toBe("Slack açıldı");
  });

  it("chooses between one and many", () => {
    expect(plural(1, "{count} hop", "{count} hops")).toBe("1 hop");
    expect(plural(3, "{count} hop", "{count} hops")).toBe("3 hops");
  });

  it("translates what the backend says, names and all", () => {
    expect(fromBackend("No answer in time")).toBe("No answer in time");
    setLanguage("tr");
    expect(fromBackend("No answer in time")).toBe("Zamanında yanıt gelmedi");
    expect(fromBackend("/Apps/X.app isn't an app Netwend found on this computer")).toBe(
      "/Apps/X.app, Netwend'in bu bilgisayarda bulduğu bir uygulama değil",
    );
    expect(fromBackend("A profile named apps already exists")).not.toBe("A profile named apps already exists");
    expect(fromBackend("Operation not permitted (os error 1)")).toBe("Operation not permitted (os error 1)");
    // The window's capital letter, and a reason after the sentence.
    expect(fromBackend("The DNS servers of Wi-Fi didn't change")).toBe("DNS sunucuları değişmedi: Wi-Fi");
    expect(fromBackend("Your WireGuard server didn't answer: no answer in time. wireproxy said: bad key")).toBe(
      "WireGuard sunucunuz yanıt vermedi: zamanında yanıt gelmedi. wireproxy said: bad key",
    );
    expect(fromBackend("Tor didn't connect. Your network may block it: no answer in time")).toBe(
      "Tor bağlanamadı. Ağınız onu engelliyor olabilir: zamanında yanıt gelmedi",
    );
    expect(
      fromBackend(
        "Netwend's record of how WARP was set before couldn't be read. WARP is disconnected; its mode stays as it is, so check it in the WARP app. The record is kept as /data/warp-restore.json.unreadable",
      ),
    ).toBe(
      "Netwend'in WARP'ın önceki ayarına ilişkin kaydı okunamadı. WARP'ın bağlantısı kesildi; modu olduğu gibi kaldı, bu yüzden WARP uygulamasından kontrol edin. Kayıt şu adla saklandı: /data/warp-restore.json.unreadable",
    );
  });

  it("writes numbers the way the language does", () => {
    expect(num(1234.5, 1)).toBe("1,234.5");
    expect(ms(12.34, 1)).toBe("12.3 ms");
    expect(percent(5)).toBe("5%");
    expect(list(["A", "B", "C"])).toBe("A, B, and C");
    expect(bytes(1536)).toContain("KB");
    setLanguage("tr");
    expect(num(1234.5, 1)).toBe("1.234,5");
    expect(ms(12.34, 1)).toBe("12,3 ms");
    expect(percent(5)).toBe("%5");
    expect(list(["A", "B", "C"])).toBe("A, B ve C");
  });

  it("names shortcuts for the system", () => {
    expect(shortcut("1")).toBe("⌘1");
    expect(ariaShortcut("1")).toBe("Meta+1");
    setPlatform("windows");
    expect(shortcut("1")).toBe("Ctrl+1");
    expect(ariaShortcut(",")).toBe("Control+,");
  });
});

describe("monitor", () => {
  const series = (...values: (number | null)[]): Sample[] => values.map((value, index) => ({ at: index, ms: value, error: null, route: "Direct" }));

  it("sums up a series", () => {
    const stats = summarize(series(10, 20, null, 40));
    expect(stats.sent).toBe(4);
    expect(stats.lost).toBe(1);
    expect(stats.lossPercent).toBe(25);
    expect(stats.min).toBe(10);
    expect(stats.max).toBe(40);
    expect(stats.avg).toBeCloseTo(23.33, 2);
    expect(stats.last).toBe(40);
    // The lost sample breaks the chain: only 10 to 20 counts.
    expect(stats.jitter).toBe(10);
  });

  it("takes the 95th percentile by nearest rank", () => {
    const hundred = series(...Array.from({ length: 100 }, (_, index) => index + 1));
    expect(summarize(hundred).p95).toBe(95);
    expect(summarize(series(...Array.from({ length: 20 }, (_, index) => index + 1))).p95).toBe(19);
    expect(summarize(series(7)).p95).toBe(7);
  });

  it("has nothing to say about an empty series", () => {
    const stats = summarize([]);
    expect(stats).toMatchObject({ sent: 0, lost: 0, lossPercent: 0, avg: null, p95: null, jitter: null, last: null });
    expect(quality(stats)).toBe("none");
    expect(quality(summarize(series(null, null)))).toBe("none");
  });

  it("grades a series", () => {
    expect(quality(summarize(series(20, 22, 21, 23)))).toBe("good");
    expect(quality(summarize(series(90, 92, 91)))).toBe("fair");
    expect(quality(summarize(series(20, 45, 20, 45)))).toBe("fair");
    expect(quality(summarize(series(200, 201)))).toBe("poor");
    expect(quality(summarize(series(20, null, 20, 20)))).toBe("poor");
  });

  it("takes a host name or an address, once", () => {
    expect(cleanHost("  Example.COM ")).toBe("example.com");
    expect(hostProblem("", [])).toBe("empty");
    expect(hostProblem("example.com", [])).toBeNull();
    expect(hostProblem("1.1.1.1", [])).toBeNull();
    expect(hostProblem("2606:4700:4700::1111", [])).toBeNull();
    expect(hostProblem("https://example.com/path", [])).toBe("invalid");
    expect(hostProblem("exa mple.com", [])).toBe("invalid");
    expect(hostProblem("Example.com", ["example.com"])).toBe("duplicate");
  });

  it("starts from hosts it can measure", () => {
    expect(defaultHosts.every((host) => hostProblem(host, []) === null)).toBe(true);
  });
});

describe("trace", () => {
  const hop = (ttl: number, ...samplesMs: (number | null)[]): Hop => ({ ttl, address: `10.0.0.${ttl}`, samplesMs });
  const report = (change: Partial<TraceReport>): TraceReport => ({
    host: "example.com",
    address: "203.0.113.7",
    hops: [hop(1, 1), hop(2, 5)],
    reached: true,
    gaveUpAfterSilence: null,
    error: null,
    ...change,
  });

  it("marks a hop only when the delay stays", () => {
    expect([...delayStarts([hop(1, 2), hop(2, 5), hop(3, 60), hop(4, 62), hop(5, 61)])]).toEqual([3]);
    // A router that answers slowly but forwards quickly.
    expect([...delayStarts([hop(1, 2), hop(2, 90), hop(3, 6), hop(4, 7)])]).toEqual([]);
    // Silent hops are skipped.
    expect([...delayStarts([hop(1, 2), hop(2, null), hop(3, 70), hop(4, 71)])]).toEqual([3]);
    expect([...delayStarts([])]).toEqual([]);
  });

  it("says how the trace ended", () => {
    expect(verdict(report({}), "Direct", false)).toMatchObject({ tone: "ok" });
    expect(verdict(report({}), "Direct", true).tone).toBe("warn");
    expect(verdict(report({ error: CANCELED }), "Direct", false)).toEqual({ tone: "muted", text: "Canceled after 2 hops." });
    expect(verdict(report({ error: CANCELED, hops: [hop(1, 1)] }), "Direct", false).text).toBe("Canceled after 1 hop.");
    expect(verdict(report({ error: "Name not found" }), "Direct", false)).toEqual({ tone: "warn", text: "Name not found" });
    expect(verdict(report({ reached: false, gaveUpAfterSilence: 6 }), "Cloudflare WARP", false).text).toContain("WARP");
    expect(verdict(report({ reached: false }), "Direct", false).text).toContain("Didn't reach example.com within 2 hops");
  });
});

describe("dns", () => {
  const resolver = (name: string, address: string, system: boolean, addresses: string[], medianMs: number | null = 10): ResolverReport => ({
    name,
    address,
    system,
    medianMs,
    answered: addresses.length ? 1 : 0,
    answers: [{ name: "www.wikipedia.org", ms: medianMs, addresses, rcode: 0, error: null }],
  });

  it("notices when this computer's resolver stands alone", () => {
    const publics = [resolver("Cloudflare", "1.1.1.1", false, ["203.0.113.1", "203.0.113.2"]), resolver("Google", "8.8.8.8", false, ["203.0.113.2"])];
    expect(divergent([resolver("System", "192.168.1.1", true, ["203.0.113.2"]), ...publics])).toBeNull();
    expect(divergent([resolver("System", "192.168.1.1", true, ["198.51.100.9"]), ...publics])?.address).toBe("192.168.1.1");
    expect(divergent([resolver("System", "192.168.1.1", true, []), ...publics])).toBeNull();
    expect(divergent(publics)).toBeNull();
  });

  it("keeps this computer's resolver apart from a public one at the same address", () => {
    const own = resolver("System", "1.1.1.1", true, ["203.0.113.1"], 1);
    const open = resolver("Cloudflare", "1.1.1.1", false, ["203.0.113.1"], 14);
    expect(resolverKey(own)).not.toBe(resolverKey(open));
    expect(publicMedian([own, open], "1.1.1.1")).toBe(14);
    expect(publicMedian([own], "1.1.1.1")).toBeNull();
    expect(publicMedian(null, "1.1.1.1")).toBeNull();
  });

  it("reads the servers a choice stands for", () => {
    expect(serversOf({ kind: "automatic" })).toEqual([]);
    expect(serversOf({ kind: "custom", text: "1.1.1.1, 9.9.9.9\n2606:4700:4700::1111" })).toEqual(["1.1.1.1", "9.9.9.9", "2606:4700:4700::1111"]);
    expect(serversOf({ kind: "custom", text: "" })).toBeNull();
    expect(serversOf({ kind: "custom", text: "dns.example.com" })).toBeNull();
    expect(serversOf({ kind: "custom", text: "1.1.1.1 1.0.0.1 8.8.8.8 8.8.4.4 9.9.9.9" })).toBeNull();
    expect(sameServers(["1.1.1.1"], ["1.1.1.1"])).toBe(true);
    expect(sameServers(["1.1.1.1"], ["1.0.0.1"])).toBe(false);
    expect(sameServers(["1.1.1.1"], [])).toBe(false);
  });

  it("leaves IPv6 servers out only where the connection has no IPv6", () => {
    const both = ["1.1.1.1", "2606:4700:4700::1111"];
    expect(inUse(both, { servers: ["1.1.1.1"], ipv4Only: true })).toBe(true);
    // The network's own are still asked over IPv6, so this isn't done yet.
    expect(inUse(both, { servers: ["1.1.1.1"] })).toBe(false);
    expect(inUse(both, { servers: both })).toBe(true);
  });
});

describe("the connection's pulse", () => {
  const beats = [20, 22, null, 21, 90].map((ms, index) => ({ at: index, ms }));

  it("takes the middle of the answers as the usual time", () => {
    expect(typical(beats)).toBe(22);
    expect(typical([{ at: 0, ms: null }])).toBeNull();
  });

  it("starts over after a pause", () => {
    expect(add([{ at: 0, ms: 20 }], { at: 1000, ms: 21 })).toHaveLength(2);
    expect(add([{ at: 0, ms: 20 }], { at: 60_000, ms: 21 })).toEqual([{ at: 60_000, ms: 21 }]);
  });

  it("judges a time by how much it rose, and by itself once it is long", () => {
    expect(judge(24, 21)).toBe("good");
    expect(judge(60, 21)).toBe("slow");
    expect(judge(95, 90)).toBe("good");
    expect(judge(170, 165)).toBe("slow");
    expect(judge(320, 310)).toBe("bad");
    expect(judge(130, 21)).toBe("bad");
    expect(judge(null, 21)).toBe("bad");
  });

  it("rises with longer times, falls with shorter ones, and stays in reach", () => {
    expect(swing(21, 21)).toBe(0);
    expect(swing(40, 21)).toBeGreaterThan(swing(25, 21));
    expect(swing(12, 21)).toBeLessThan(0);
    expect(swing(5000, 21)).toBeLessThanOrEqual(1);
    expect(swing(null, 21)).toBe(1);
  });
});

describe("the icon's menu", () => {
  const choice: Choice = { scope: "all", method: "no-tunnel" };
  const named = (items: TrayItem[], label: string) => items.find((item) => item.kind !== "line" && item.label === label);

  it("connects while nothing runs, and disconnects while something does", () => {
    const off = connectionItems({ snapshot: snapshot(), choice, pending: false });
    expect(named(off, "Connect")).toBeDefined();
    expect(named(off, "Disconnect")).toBeUndefined();
    const on = connectionItems({ snapshot: running(warp), choice, pending: false });
    expect(named(on, "Disconnect")).toMatchObject({ enabled: true });
    expect(named(on, "Connect")).toBeUndefined();
  });

  it("marks what is on, not what was chosen for later", () => {
    const how = named(connectionItems({ snapshot: running(warp), choice, pending: false }), "How to connect");
    const marked = how?.kind === "menu" ? how.items.filter((item) => item.kind === "choice" && item.checked) : [];
    expect(marked).toMatchObject([{ label: "WARP app" }]);
  });

  it("offers nothing that changes the connection while it changes", () => {
    const items = connectionItems({ snapshot: running(warp), choice, pending: true });
    for (const label of ["Disconnect", "How to connect", "What to connect"]) expect(named(items, label)).toMatchObject({ enabled: false });
  });

  it("reads back what it wrote, and nothing else", () => {
    const connect = named(connectionItems({ snapshot: snapshot(), choice, pending: false }), "Connect");
    expect(connect?.kind === "action" && trayAction(connect.id)).toEqual({ do: "connect" });
    const router = named(moreItems(null), "Router page");
    expect(router?.kind === "action" && trayAction(router.id)).toEqual({ do: "router" });
    expect(trayAction("open")).toBeNull();
    expect(trayAction("{}")).toBeNull();
  });
});

describe("normal DNS or DNS over HTTPS", () => {
  const preset = { kind: "preset" as const, preset: { id: "cloudflare", name: "Cloudflare", servers: ["1.1.1.1"], note: "" } };
  const reached = (_provider: string) => false;

  it("is asked on macOS for a provider, unless it can't be reached over HTTPS", () => {
    const asks = (installed: string | null, unreachable = reached) => asksEncryption("macos", preset, ["1.1.1.1"], {}, { supported: true, installed }, unreachable);
    expect(asks(null)).toBe(true);
    expect(asks("cloudflare")).toBe(true);
    expect(asks(null, (id) => id === "cloudflare")).toBe(false);
    // A profile that is installed answers in place of the servers, and may have to go.
    expect(asks("google", (id) => id === "cloudflare")).toBe(true);
    // Before the profile is read, nothing is decided for the user.
    expect(asksEncryption("macos", preset, ["1.1.1.1"], {}, null, reached)).toBe(true);
    expect(asksEncryption("macos", preset, ["1.1.1.1"], {}, { supported: false, installed: null }, reached)).toBe(false);
    expect(asksEncryption("macos", { kind: "custom", text: "1.1.1.1" }, ["1.1.1.1"], {}, { supported: true, installed: null }, reached)).toBe(false);
  });

  it("is asked on Windows for the servers it can encrypt", () => {
    const asks = (servers: string[], encryptable?: string[]) => asksEncryption("windows", preset, servers, { encryptable }, null, reached);
    expect(asks(["1.1.1.1"], ["1.1.1.1"])).toBe(true);
    expect(asks(["192.0.2.1"], ["1.1.1.1"])).toBe(false);
    expect(asks([], ["1.1.1.1"])).toBe(false);
    expect(asks(["1.1.1.1"])).toBe(false);
  });

  it("can be turned off on Windows where Netwend turned it on", () => {
    const servers = ["1.1.1.1"];
    expect(canDecrypt({ servers, encryption: "on", encryptable: ["1.1.1.1"] })).toBe(true);
    // Turned on in Windows Settings, or off anyway.
    expect(canDecrypt({ servers, encryption: "on", encryptable: ["8.8.8.8"] })).toBe(false);
    expect(canDecrypt({ servers, encryption: "off", encryptable: ["1.1.1.1"] })).toBe(false);
  });
});
