// What Checkup concludes from what it measured.

import { afterEach, describe, expect, it } from "vitest";
import { activities, finding, jitter, median, NOTHING, parts, stretchOf, type Reach, type Readings } from "../src/checkup";
import { cancelRun, currentRuns, forgetRuns, startCheckup } from "../src/runs";
import type { Backend, Hop, LoadReport } from "../src/types";

const reach = (...samples: number[]): Reach => ({ samples, sent: samples.length });
/** Ten answers of `ms`. */
const steady = (ms: number) => reach(...Array<number>(10).fill(ms));

function load(addedMs: number, down: number, up: number): LoadReport {
  return {
    idle: { phase: "idle", medianMs: 15, mbps: null },
    download: { phase: "download", medianMs: 15 + addedMs, mbps: down },
    upload: { phase: "upload", medianMs: 15, mbps: up },
    addedMs,
    grade: "A",
    rpm: null,
    error: null,
  };
}

const good: Readings = {
  ...NOTHING,
  kind: "Wi-Fi",
  router: steady(3),
  provider: steady(10),
  internet: steady(15),
  dns: { ms: 12, best: 15 },
  load: load(8, 200, 40),
};
const found = (change: Partial<Readings>) => finding({ ...good, ...change });

describe("where a connection is slow", () => {
  it("finds nothing wrong with a good one", () => {
    expect(finding(good)).toBe("fine");
    expect(stretchOf("fine")).toBe(null);
  });

  it("tells no network from no internet", () => {
    expect(finding(NOTHING)).toBe("offline");
    expect(found({ internet: null })).toBe("no-internet");
  });

  it("blames the nearest trouble, since it slows all that follows", () => {
    expect(found({ router: steady(60), provider: steady(200), internet: steady(300) })).toBe("home");
    expect(found({ router: { samples: Array<number>(7).fill(3), sent: 10 } })).toBe("home");
  });

  it("forgives a Wi-Fi one or two late answers", () => {
    expect(found({ router: reach(3, 4, 95, 3, 2, 3, 110, 4, 3, 3) })).toBe("fine");
    expect(found({ router: reach(3, 4, 95, 3, 120, 3, 110, 4, 3, 3) })).toBe("home");
  });

  it("tells the provider's line from what lies beyond it", () => {
    expect(found({ provider: steady(90), internet: steady(95) })).toBe("line");
    expect(found({ internet: steady(190) })).toBe("beyond");
    // Its router is slow to answer, but passes traffic on quickly.
    expect(found({ provider: steady(90) })).toBe("fine");
    expect(found({ internet: { samples: Array<number>(7).fill(15), sent: 10 } })).toBe("line");
    expect(found({ provider: null, internet: steady(190) })).toBe("line");
  });

  it("doesn't guess where the router said nothing, or a tunnel hides the way", () => {
    expect(found({ router: null, internet: steady(190) })).toBe("unclear");
    expect(found({ router: null })).toBe("fine");
    expect(found({ tunneled: true, provider: null, internet: steady(190) })).toBe("tunnel");
  });

  it("looks at names, the busy line, its speed, and the sites last", () => {
    expect(found({ dns: { ms: 240, best: 20 } })).toBe("dns");
    expect(found({ dns: { ms: null, best: 20 } })).toBe("dns");
    // A network that lets no other resolver through.
    expect(found({ dns: { ms: null, best: null } })).toBe("fine");
    expect(found({ load: load(180, 200, 40) })).toBe("busy");
    expect(found({ load: load(8, 6, 2) })).toBe("narrow");
    expect(found({ silent: ["example.com"] })).toBe("site");
  });
});

describe("what a connection is good enough for", () => {
  it("says so only once the line was filled", () => {
    expect(activities({ ...good, load: null })).toBe(null);
    expect(activities(good)).toEqual({ calls: "good", games: "good", films: "good", browsing: "good" });
  });

  it("judges each by what it needs", () => {
    expect(activities({ ...good, load: load(8, 4, 3) })).toEqual({ calls: "good", games: "good", films: "poor", browsing: "fair" });
    expect(activities({ ...good, internet: steady(180) })).toMatchObject({ calls: "fair", games: "poor", films: "good" });
  });
});

describe("the way as it is drawn", () => {
  it("gives each stretch only the delay it adds", () => {
    expect(parts(good).map((part) => part.ms)).toEqual([3, 7, 5]);
    expect(parts({ ...good, provider: null }).map((part) => part.ms)).toEqual([3, null, 12]);
    expect(parts({ ...good, internet: steady(9) })[2].ms).toBe(0);
    expect(parts(NOTHING).every((part) => part.ms === null && part.beats.length === 0)).toBe(true);
  });

  it("raises an answer by how late it was", () => {
    const [home] = parts({ ...good, router: reach(3, 30, 200) });
    expect(home.beats.map((beat) => beat.grade)).toEqual(["good", "fair", "poor"]);
    const [low, high, highest] = home.beats.map((beat) => beat.height);
    expect(low).toBeLessThan(high);
    expect(high).toBeLessThan(highest);
    expect(highest).toBeLessThanOrEqual(1);
  });

  it("counts in the middle and from one answer to the next", () => {
    expect(median([])).toBe(null);
    expect(median([9, 1, 5])).toBe(5);
    expect(median([1, 3])).toBe(2);
    expect(jitter([10, 14, 8])).toBe(5);
  });
});

describe("a run", () => {
  const ping = (host: string, samplesMs: number[], error: string | null = null) => ({ host, sent: 10, received: samplesMs.length, samplesMs, stats: null, error });
  const hop = (ttl: number, address: string | null, ms: number): Hop => ({ ttl, address, samplesMs: address ? [ms, ms, ms] : [null, null, null] });

  /** A backend with a router at 192.168.1.1 and `hops` behind it; `asked` hears each ping. */
  function backend(hops: Hop[], times: Record<string, number>, asked: string[] = []): Backend {
    let ended = false;
    return {
      networkInfo: async () => ({
        network: { supported: true, interface: { name: "en0", kind: "Wi-Fi" }, gateway: "192.168.1.1", internetVia: "en0", tunnels: [], dns: [], dhcp: null, error: null },
        router: null,
      }),
      ping: async (host: string) => {
        asked.push(host);
        return host in times ? ping(host, Array<number>(10).fill(times[host])) : ping(host, [], "No route to host. If this is your router, ...");
      },
      traceRoute: async (_host: string, onHop: (hop: Hop) => void) => {
        for (const next of hops) if (!ended) onHop(next);
        return { error: null };
      },
      cancelRun: async () => {
        ended = true;
      },
      compareResolvers: async () => [
        { system: true, medianMs: 12 },
        { system: false, medianMs: 18 },
      ],
      checkConnection: async () => ({ targets: [{ name: "Internet", ok: true }, { name: "example.com", ok: false }] }),
      testLatency: async () => ({ samplesMs: [20, null, 22], sent: 3 }),
      loadTest: async () => load(8, 200, 40),
    } as unknown as Backend;
  }
  const last = () => currentRuns().checkup!;

  afterEach(forgetRuns);

  it("asks the router, the provider past a second router at home, and the internet", async () => {
    const asked: string[] = [];
    const hops = [hop(1, "192.168.1.1", 3), hop(2, "192.168.0.1", 4), hop(3, "10.20.0.1", 9), hop(4, "203.0.113.1", 12)];
    await startCheckup(backend(hops, { "192.168.1.1": 3, "10.20.0.1": 9, "1.1.1.1": 15 }, asked), ["example.com"]);
    expect(asked).toEqual(["192.168.1.1", "10.20.0.1", "1.1.1.1"]);
    expect(last()).toMatchObject({ step: null, canceled: false, failure: null });
    expect(last().readings).toMatchObject({ kind: "Wi-Fi", kept: false, silent: ["example.com"], dns: { ms: 12, best: 18 } });
    expect(finding(last().readings)).toBe("site");
  });

  it("knows the router from the route where macOS keeps Netwend from asking it", async () => {
    await startCheckup(backend([hop(1, "192.168.1.1", 3), hop(2, null, 0)], { "1.1.1.1": 15 }), []);
    expect(last().readings).toMatchObject({ kept: true, provider: null, router: { samples: [3, 3, 3], sent: 3 } });
  });

  it("asks the internet another way when it drops ping", async () => {
    await startCheckup(backend([hop(1, "192.168.1.1", 3)], { "192.168.1.1": 3 }), []);
    expect(last().readings.internet).toEqual({ samples: [20, 22], sent: 3 });
  });

  it("stops where it is canceled, and says so", async () => {
    const slow = backend([], { "192.168.1.1": 3, "1.1.1.1": 15 });
    const running = startCheckup(slow, []);
    await cancelRun(slow);
    await running;
    expect(last()).toMatchObject({ step: null, canceled: true });
    expect(last().readings.internet).toBe(null);
  });
});
