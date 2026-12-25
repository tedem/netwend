import clsx from "clsx";
import { Plus, RotateCw, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { errorMessage } from "../api";
import { Button, CopyButton, Mono, PageHeader, SectionLabel } from "../components/ui";
import { language, t } from "../i18n";
import type { Backend, MtuReport, NetworkReport, PortResult, PublicInfo } from "../types";

/** Ports people ask about, with what usually listens there. */
const knownPorts: Record<number, string> = {
  443: "HTTPS",
  80: "HTTP",
  22: "SSH",
  53: "DNS over TCP",
  853: "DNS over TLS",
  3389: "Remote Desktop",
  5900: "Screen Sharing",
  25565: "Minecraft",
  27015: "Steam games",
};

const hours = (seconds: number) =>
  seconds % 3600 === 0 ? t("{count} h", { count: seconds / 3600 }) : t("{count} min", { count: Math.round(seconds / 60) });

export function Network({ backend }: { backend: Backend }) {
  const [report, setReport] = useState<NetworkReport | null>(null);
  const [publicInfo, setPublicInfo] = useState<PublicInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  async function load() {
    if (loading) return;
    setLoading(true);
    setFailure(null);
    try {
      const [network, seen] = await Promise.all([backend.networkInfo(), backend.publicInfo()]);
      setReport(network);
      setPublicInfo(seen);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  return (
    <div className="flex flex-col gap-7 px-6 pt-5 pb-8">
      <PageHeader
        title={t("Network")}
        description={t("What this computer's connection is made of, and what gets through it. Nothing here changes a setting.")}
        actions={
          <Button size="sm" variant="ghost" onClick={() => void load()} disabled={loading}>
            <RotateCw className={clsx("size-3", loading && "animate-spin")} aria-hidden />
            {loading ? t("Reading") : t("Read again")}
          </Button>
        }
      />
      {failure && <p className="selectable font-mono text-[12px] text-bad">{failure}</p>}
      <Connection report={report} />
      <SeenFromOutside info={publicInfo} />
      <PathMtu backend={backend} tunnelMtu={report?.network.tunnels.find((tunnel) => tunnel.name === report.network.internetVia)?.mtu ?? null} />
      <Ports backend={backend} />
    </div>
  );
}

function Facts({ children }: { children: ReactNode }) {
  return (
    <dl className="grid grid-cols-[9rem_1fr] rounded-xl bg-bg-1 px-4 py-1.5 shadow-[inset_0_0_0_1px_var(--color-line)]">{children}</dl>
  );
}

function Fact({ label, children, copy }: { label: string; children: ReactNode; copy?: string }) {
  return (
    <div className="group col-span-2 grid h-9 grid-cols-subgrid items-center border-b border-line last:border-b-0">
      <dt className="text-[12.5px] text-fg-3">{label}</dt>
      <dd className="flex min-w-0 items-center gap-1.5 text-[13px] text-fg">
        {children}
        {copy && (
          <span className="flex h-5 items-center overflow-hidden opacity-0 transition-opacity group-hover:opacity-100">
            <CopyButton value={copy} label={t("Copy {label}", { label: language() === "en" ? label.toLowerCase() : label })} />
          </span>
        )}
      </dd>
    </div>
  );
}

function Placeholder({ rows }: { rows: number }) {
  return (
    <Facts>
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className="col-span-2 grid h-9 grid-cols-subgrid items-center border-b border-line last:border-b-0">
          <span className="h-3 w-20 animate-pulse rounded bg-bg-3" />
          <span className="h-3 w-40 animate-pulse rounded bg-bg-3" />
        </div>
      ))}
    </Facts>
  );
}

function Connection({ report }: { report: NetworkReport | null }) {
  if (!report) {
    return (
      <section>
        <SectionLabel>{t("This connection")}</SectionLabel>
        <Placeholder rows={6} />
      </section>
    );
  }
  const { network, router } = report;
  const tunnel = network.tunnels.find((candidate) => candidate.name === network.internetVia);
  const viaTunnel = tunnel !== undefined && network.internetVia !== network.interface?.name;
  const warpTunnel = viaTunnel && network.dns.some((server) => server.startsWith("127.0.2."));

  if (!network.supported) {
    return (
      <section>
        <SectionLabel>{t("This connection")}</SectionLabel>
        <p className="text-[13px] text-fg-3">{t("Reading the connection works on macOS and Windows.")}</p>
      </section>
    );
  }

  return (
    <section>
      <SectionLabel>{t("This connection")}</SectionLabel>
      {network.error && !network.interface ? (
        <p className="rounded-lg bg-warn/8 px-3 py-2.5 text-[12.5px] text-warn">{network.error}</p>
      ) : (
        <Facts>
          {network.interface && (
            <Fact label={t("Connection")}>
              {t(network.interface.kind)}
              <Mono className="text-fg-3">{network.interface.name}</Mono>
            </Fact>
          )}
          {network.interface?.ipv4 && (
            <Fact label={t("Address")} copy={network.interface.ipv4}>
              <Mono className="text-fg">
                {network.interface.ipv4}
                {network.interface.prefix !== null && <span className="text-fg-3">/{network.interface.prefix}</span>}
              </Mono>
              {network.interface.ipv6 && <span className="text-[12px] text-fg-3">{t("and IPv6")}</span>}
            </Fact>
          )}
          {network.gateway && (
            <Fact label={t("Router")} copy={network.gateway}>
              <Mono className="text-fg">{network.gateway}</Mono>
              <RouterPing router={router} />
            </Fact>
          )}
          {network.dhcp && (
            <Fact label={t("Address from")}>
              {network.dhcp.server ? (
                <>
                  {t("DHCP at")} <Mono>{network.dhcp.server}</Mono>
                </>
              ) : (
                "DHCP"
              )}
              {network.dhcp.leaseSeconds !== null && <span className="text-[12px] text-fg-3">{t("for {duration}", { duration: hours(network.dhcp.leaseSeconds) })}</span>}
            </Fact>
          )}
          {network.dns.length > 0 && (
            <Fact label={t("DNS servers")}>
              <Mono className="truncate text-fg">{network.dns.join(", ")}</Mono>
              {warpTunnel && <span className="shrink-0 text-[12px] text-fg-3">{t("WARP's resolver")}</span>}
            </Fact>
          )}
          {network.interface?.mtu != null && (
            <Fact label={t("MTU")}>
              <Mono className="text-fg">{network.interface.mtu}</Mono>
              <span className="text-[12px] text-fg-3">{t("bytes a packet on {kind}", { kind: t(network.interface.kind) })}</span>
            </Fact>
          )}
          {viaTunnel && (
            <Fact label={t("Internet through")}>
              <span className="size-1.5 rounded-full bg-tide shadow-[0_0_8px_var(--color-tide)]" aria-hidden />
              {warpTunnel ? t("Cloudflare WARP") : t("A VPN tunnel")}
              <Mono className="text-fg-3">
                {tunnel.name}
                {tunnel.mtu !== null && `, MTU ${tunnel.mtu}`}
              </Mono>
            </Fact>
          )}
        </Facts>
      )}
      {router?.error && (
        <p className="mt-2 text-[12px] leading-relaxed text-fg-3">
          {t("The router didn't answer ping.")} {router.error.startsWith("No route") ? t(routerBlockedHint) : t(router.error)}
        </p>
      )}
    </section>
  );
}

const routerBlockedHint =
  "macOS keeps apps off the local network until allowed: Turn Netwend on in System Settings, Privacy & Security, Local Network. Some routers also ignore ping.";

function RouterPing({ router }: { router: NetworkReport["router"] }) {
  if (!router) return null;
  if (!router.stats) return <span className="text-[12px] text-fg-3">{t("no ping reply")}</span>;
  const { avgMs, jitterMs } = router.stats;
  // A router on the same network answers in a few milliseconds; much more
  // usually means a busy Wi-Fi channel.
  const tone = avgMs < 10 ? "text-ok" : avgMs < 30 ? "text-warn" : "text-bad";
  return (
    <span className="flex items-baseline gap-1.5 text-[12px]">
      <span className={clsx("font-mono tabular", tone)}>{avgMs.toFixed(1)} ms</span>
      <span className="text-fg-3">
        ±{jitterMs.toFixed(1)}, {t("{received} of {sent} answered", { received: router.received, sent: router.sent })}
      </span>
    </span>
  );
}

function SeenFromOutside({ info }: { info: PublicInfo | null }) {
  return (
    <section>
      <SectionLabel>{t("Seen from the internet")}</SectionLabel>
      {!info ? (
        <Placeholder rows={3} />
      ) : info.error ? (
        <p className="rounded-lg bg-bg-1 px-3 py-2.5 text-[12.5px] text-fg-2">{info.error}</p>
      ) : (
        <Facts>
          {info.ip && (
            <Fact label={t("Public address")} copy={info.ip}>
              <Mono className="text-fg">{info.ip}</Mono>
            </Fact>
          )}
          {info.country && <Fact label={t("Placed in")}>{countryName(info.country)}</Fact>}
          {info.colo && (
            <Fact label={t("Cloudflare site")}>
              <Mono className="text-fg">{info.colo}</Mono>
              <span className="text-[12px] text-fg-3">{t("the data center that answered")}</span>
            </Fact>
          )}
          {info.warp !== null && (
            <Fact label={t("Through WARP")}>
              {info.warp ? t("Yes, websites see Cloudflare's address") : t("No, websites see your provider's address")}
            </Fact>
          )}
        </Facts>
      )}
      <p className="mt-2 text-[11.5px] text-fg-3">{t("Asked of Cloudflare at 1.1.1.1, which sees only the request itself.")}</p>
    </section>
  );
}

function countryName(code: string) {
  try {
    return new Intl.DisplayNames([language()], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** The scale the MTU meter draws, in bytes. */
const MTU_FLOOR = 1200;
const MTU_CEILING = 1500;

function PathMtu({ backend, tunnelMtu }: { backend: Backend; tunnelMtu: number | null }) {
  const [host, setHost] = useState("1.1.1.1");
  const [report, setReport] = useState<MtuReport | null>(null);
  const [measuring, setMeasuring] = useState(false);

  async function measure(event?: FormEvent) {
    event?.preventDefault();
    if (measuring || !host.trim()) return;
    setMeasuring(true);
    setReport(null);
    try {
      setReport(await backend.pathMtu(host.trim()));
    } catch (error) {
      setReport({ host, mtu: null, error: errorMessage(error) });
    } finally {
      setMeasuring(false);
    }
  }

  const mtu = report?.mtu ?? null;
  const share = mtu === null ? 0 : Math.min(1, Math.max(0.02, (mtu - MTU_FLOOR) / (MTU_CEILING - MTU_FLOOR)));
  let verdict: string | null = null;
  if (mtu !== null) {
    if (mtu >= 1500) verdict = t("Full-size packets get through, as on an ordinary connection.");
    else if (tunnelMtu !== null && mtu <= tunnelMtu)
      verdict = t("The tunnel sets this: It wraps each packet in its own, so it carries {mtu} bytes at most. That's expected and nothing to fix.", { mtu });
    else
      verdict = t(
        "Something on the way only carries {mtu} bytes. Larger packets are split or dropped, which some sites and games handle badly. Usually a VPN, a PPPoE line (1492), or a mobile network is the cause.",
        { mtu },
      );
  }

  return (
    <section>
      <SectionLabel>{t("Largest packet")}</SectionLabel>
      <form onSubmit={(event) => void measure(event)} className="flex items-center gap-2">
        <HostInput value={host} onChange={setHost} label={t("Host to measure the path to")} />
        <Button variant="primary" busy={measuring} disabled={!host.trim()} className="w-24">
          {measuring ? t("Measuring") : t("Measure")}
        </Button>
      </form>
      <AnimatePresence initial={false}>
        {report && (
          <motion.div
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.2 }}
            className="mt-3 rounded-xl bg-bg-1 px-4 py-3 shadow-[inset_0_0_0_1px_var(--color-line)]"
          >
            {mtu === null ? (
              <p className="text-[12.5px] text-warn">{report.error}</p>
            ) : (
              <>
                <div className="flex items-baseline gap-2">
                  <span className="font-mono text-[22px] leading-7 text-fg tabular">{mtu}</span>
                  <span className="text-[12.5px] text-fg-3">{t("bytes reach {host} in one piece", { host: report.host })}</span>
                </div>
                <div className="relative mt-3 h-1.5 rounded-full bg-bg-3" aria-hidden>
                  <motion.span
                    className="absolute inset-y-0 left-0 rounded-full bg-gradient-to-r from-tide to-accent"
                    initial={{ width: 0 }}
                    animate={{ width: `${share * 100}%` }}
                    transition={{ type: "spring", stiffness: 180, damping: 28 }}
                  />
                </div>
                <div className="mt-1 flex justify-between font-mono text-[10.5px] text-fg-3 tabular" aria-hidden>
                  <span>{MTU_FLOOR}</span>
                  <span>{MTU_CEILING}</span>
                </div>
                <p className="mt-2 text-[12.5px] leading-relaxed text-fg-2">{verdict}</p>
              </>
            )}
          </motion.div>
        )}
      </AnimatePresence>
      <p className="mt-2 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Pings with \"don't fragment\" set, halving the gap between sizes that pass and sizes that don't. It takes about ten pings and needs a host that answers ping.",
        )}
      </p>
    </section>
  );
}

function HostInput({ value, onChange, label }: { value: string; onChange: (value: string) => void; label: string }) {
  return (
    <input
      value={value}
      onChange={(event) => onChange(event.target.value)}
      aria-label={label}
      spellCheck={false}
      className="h-8 min-w-0 flex-1 rounded-md bg-bg-1 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
    />
  );
}

function Ports({ backend }: { backend: Backend }) {
  const [host, setHost] = useState("tedem.dev");
  const [ports, setPorts] = useState<number[]>([80, 443]);
  const [extra, setExtra] = useState("");
  const [results, setResults] = useState<PortResult[] | null>(null);
  const [checkedHost, setCheckedHost] = useState("");
  const [checking, setChecking] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const toggle = (port: number) =>
    setPorts((current) => (current.includes(port) ? current.filter((item) => item !== port) : [...current, port].sort((a, b) => a - b)));

  function addExtra(event: FormEvent) {
    event.preventDefault();
    const port = Number(extra);
    if (!Number.isInteger(port) || port < 1 || port > 65535) return;
    setPorts((current) => (current.includes(port) ? current : [...current, port].sort((a, b) => a - b)));
    setExtra("");
  }

  async function check(event: FormEvent) {
    event.preventDefault();
    if (checking || !host.trim() || ports.length === 0) return;
    setChecking(true);
    setFailure(null);
    try {
      setResults(await backend.checkPorts(host.trim(), ports));
      setCheckedHost(host.trim());
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setChecking(false);
    }
  }

  const choices = [...new Set([...Object.keys(knownPorts).map(Number), ...ports])].sort((a, b) => a - b);
  const extraValid = /^\d{1,5}$/.test(extra) && Number(extra) >= 1 && Number(extra) <= 65535;

  return (
    <section>
      <SectionLabel>{t("Open ports")}</SectionLabel>
      <form onSubmit={(event) => void check(event)} className="flex items-center gap-2">
        <HostInput value={host} onChange={setHost} label={t("Host to check ports on")} />
        <Button variant="primary" busy={checking} disabled={!host.trim() || ports.length === 0} className="w-24">
          {checking ? t("Checking") : t("Check")}
        </Button>
      </form>
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        {choices.map((port) => {
          const on = ports.includes(port);
          return (
            <button
              key={port}
              type="button"
              aria-pressed={on}
              onClick={() => toggle(port)}
              className={clsx(
                "flex h-6 items-center gap-1.5 rounded-md px-2 text-[11.5px] transition-colors",
                on
                  ? "bg-accent/14 text-fg shadow-[inset_0_0_0_1px_rgb(139_157_255/0.45)]"
                  : "bg-bg-1 text-fg-3 shadow-[inset_0_0_0_1px_var(--color-line)] hover:text-fg",
              )}
            >
              <span className="font-mono tabular">{port}</span>
              {knownPorts[port] && <span className={on ? "text-fg-2" : "text-fg-3"}>{t(knownPorts[port])}</span>}
              {on && !knownPorts[port] && <X className="size-3" aria-label={t("Remove")} />}
            </button>
          );
        })}
        <form onSubmit={addExtra} className="flex items-center">
          <input
            value={extra}
            onChange={(event) => setExtra(event.target.value.replace(/\D/g, "").slice(0, 5))}
            placeholder={t("Port")}
            aria-label={t("Another port")}
            inputMode="numeric"
            className="h-6 w-16 rounded-l-md bg-bg-1 px-2 font-mono text-[11.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
          />
          <button
            type="submit"
            disabled={!extraValid}
            aria-label={t("Add port")}
            className="grid h-6 w-6 place-items-center rounded-r-md bg-bg-2 text-fg-3 shadow-[inset_0_0_0_1px_var(--color-line)] hover:text-fg disabled:opacity-50"
          >
            <Plus className="size-3" aria-hidden />
          </button>
        </form>
      </div>

      {failure && <p className="selectable mt-3 font-mono text-[12px] text-bad">{failure}</p>}

      {results && (
        <ul aria-label={t("Ports on {host}", { host: checkedHost })} className="mt-3 overflow-hidden rounded-xl bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)]">
          {results.map((result) => (
            <li key={result.port} className="flex h-9 items-center gap-3 border-b border-line px-4 last:border-b-0">
              <span
                className={clsx("size-1.5 rounded-full", result.open ? "bg-ok shadow-[0_0_8px_var(--color-ok)]" : "bg-fg-3/50")}
                aria-hidden
              />
              <span className="w-14 font-mono text-[12.5px] text-fg tabular">{result.port}</span>
              <span className="flex-1 text-[12.5px] text-fg-3">{knownPorts[result.port] ? t(knownPorts[result.port]) : ""}</span>
              <span className={clsx("text-[12.5px]", result.open ? "text-ok" : "text-fg-3")}>
                {result.open ? t("Open") : result.error === "No answer in time" ? t("No answer") : t("Closed")}
              </span>
              <span className="w-16 text-right font-mono text-[12px] text-fg-2 tabular">
                {result.ms !== null ? `${result.ms.toFixed(0)} ms` : "—"}
              </span>
            </li>
          ))}
        </ul>
      )}
      <p className="mt-2 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Opens a TCP connection to each port and closes it at once. \"No answer\" usually means a firewall drops the attempt; UDP ports, which voice and many games use, can't be checked this way.",
        )}
      </p>
    </section>
  );
}
