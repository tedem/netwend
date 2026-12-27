import clsx from "clsx";
import { RotateCw } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { errorMessage } from "../../api";
import { Button, CopyButton, Mono, SectionLabel } from "../../components/ui";
import { ms, num } from "../../format";
import { fromBackend, language, t } from "../../i18n";
import { useKept } from "../../kept";
import { platform } from "../../platform";
import { rich } from "../../rich";
import type { Backend, NetworkReport, PublicInfo } from "../../types";

/** The kind of connection, as the backend names it: "Wi-Fi", "Ethernet", or "Network". */
function kindName(kind: string): string {
  return kind === "Ethernet" ? t("Ethernet") : kind === "Network" ? t("Network") : kind;
}

/** What this computer's connection is made of, and how it looks from outside. */
export function ThisConnection({ backend }: { backend: Backend }) {
  const [report, setReport] = useKept<NetworkReport | null>("network.report", null);
  const [publicInfo, setPublicInfo] = useKept<PublicInfo | null>("network.public", null);
  const [loading, setLoading] = useKept("network.loading", false);
  const [failure, setFailure] = useKept<string | null>("network.failure", null);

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

  // The first time only: What was read stays while the app is open.
  useEffect(() => {
    if (!report) void load();
  }, []);

  return (
    <div className="flex flex-col gap-7">
      {failure && (
        <p role="alert" className="selectable text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}
      {(report || !failure) && <Connection report={report} loading={loading} onRead={() => void load()} />}
      {(publicInfo || !failure) && <SeenFromOutside info={publicInfo} />}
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
    <div className="col-span-2 grid h-9 grid-cols-subgrid items-center border-b border-line last:border-b-0">
      <dt className="text-[0.78125rem] text-fg-3">{label}</dt>
      <dd className="selectable flex min-w-0 items-center gap-1.5 text-[0.8125rem] text-fg">
        {children}
        {copy && <CopyButton value={copy} label={t("Copy: {term}", { term: label })} />}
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

function Connection({ report, loading, onRead }: { report: NetworkReport | null; loading: boolean; onRead(): void }) {
  const label = (
    <SectionLabel
      aside={
        <Button size="sm" variant="ghost" onClick={onRead} disabled={loading}>
          <RotateCw className={clsx("size-3", loading && "animate-spin")} aria-hidden />
          {loading ? t("Reading") : t("Read again")}
        </Button>
      }
    >
      {t("This connection")}
    </SectionLabel>
  );
  if (!report) {
    return (
      <section>
        {label}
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
        {label}
        <p className="text-[0.8125rem] text-fg-3">{t("Netwend can't read the connection on this system yet.")}</p>
      </section>
    );
  }

  return (
    <section>
      {label}
      {network.error && !network.interface ? (
        <p role="alert" className="selectable rounded-lg bg-warn/8 px-3 py-2.5 text-[0.78125rem] text-warn">
          {fromBackend(network.error)}
        </p>
      ) : (
        <Facts>
          {network.interface && (
            <Fact label={t("Connection")}>
              {kindName(network.interface.kind)}
              <Mono className="text-fg-3">{network.interface.name}</Mono>
            </Fact>
          )}
          {network.interface?.ipv4 && (
            <Fact label={t("Address")} copy={network.interface.ipv4}>
              <Mono className="text-fg">
                {network.interface.ipv4}
                {network.interface.prefix !== null && <span className="text-fg-3">/{network.interface.prefix}</span>}
              </Mono>
              {network.interface.ipv6 && <span className="text-[0.75rem] text-fg-3">{t("and IPv6")}</span>}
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
              <span>{network.dhcp.server ? rich("DHCP at {server}", { server: <Mono>{network.dhcp.server}</Mono> }) : "DHCP"}</span>
              {network.dhcp.leaseSeconds !== null && <span className="text-[0.75rem] text-fg-3">{lease(network.dhcp.leaseSeconds)}</span>}
            </Fact>
          )}
          {network.dns.length > 0 && (
            <Fact label={t("DNS servers")}>
              <Mono className="truncate text-fg">{network.dns.join(", ")}</Mono>
              {warpTunnel && <span className="shrink-0 text-[0.75rem] text-fg-3">{t("WARP's resolver")}</span>}
            </Fact>
          )}
          {network.interface?.mtu != null && (
            <Fact label={t("MTU")}>
              <span className="text-[0.75rem] text-fg-3">
                {rich("{size} bytes a packet on {kind}", {
                  size: <Mono className="text-[0.8125rem] text-fg">{network.interface.mtu}</Mono>,
                  kind: kindName(network.interface.kind),
                })}
              </span>
            </Fact>
          )}
          {viaTunnel && (
            <Fact label={t("Internet through")}>
              <span className="size-1.5 rounded-full bg-tide shadow-[0_0_8px_var(--color-tide)]" aria-hidden />
              {warpTunnel ? "Cloudflare WARP" : t("A VPN tunnel")}
              <Mono className="text-fg-3">
                {tunnel.name}
                {tunnel.mtu !== null && `, MTU ${tunnel.mtu}`}
              </Mono>
            </Fact>
          )}
        </Facts>
      )}
      {router?.error && (
        <p className="mt-2 text-[0.75rem] leading-relaxed text-fg-3">
          {router.error.startsWith("No route") && platform() === "macos"
            ? t("The router didn't answer ping. macOS keeps apps off the local network until allowed: Turn Netwend on in System Settings, Privacy & Security, Local Network. Some routers also ignore ping.")
            : t("The router didn't answer ping: {error}", { error: fromBackend(router.error) })}
        </p>
      )}
    </section>
  );
}

/** How long the address is lent for: "for 24 h" or "for 90 min". */
function lease(seconds: number): string {
  return seconds % 3600 === 0 ? t("for {count} h", { count: num(seconds / 3600) }) : t("for {count} min", { count: num(Math.round(seconds / 60)) });
}

function RouterPing({ router }: { router: NetworkReport["router"] }) {
  if (!router) return null;
  if (!router.stats) return <span className="text-[0.75rem] text-fg-3">{t("no ping reply")}</span>;
  const { avgMs, jitterMs } = router.stats;
  // A router on the same network answers in a few milliseconds; much more
  // usually means a busy Wi-Fi channel.
  const tone = avgMs < 10 ? "text-ok" : avgMs < 30 ? "text-warn" : "text-bad";
  return (
    <span className="flex items-baseline gap-1.5 text-[0.75rem] text-fg-3">
      {rich("{time} ±{jitter}, {received} of {sent} answered", {
        time: <span className={clsx("font-mono tabular", tone)}>{ms(avgMs, 1)}</span>,
        jitter: num(jitterMs, 1),
        received: router.received,
        sent: router.sent,
      })}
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
        <p role="alert" className="selectable rounded-lg bg-bg-1 px-3 py-2.5 text-[0.78125rem] text-fg-2">
          {fromBackend(info.error)}
        </p>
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
              <span className="text-[0.75rem] text-fg-3">{t("the data center that answered")}</span>
            </Fact>
          )}
          {info.warp !== null && (
            <Fact label={t("Through WARP")}>
              {info.warp ? t("Yes, websites see Cloudflare's address") : t("No, websites see your provider's address")}
            </Fact>
          )}
        </Facts>
      )}
      <p className="mt-2 text-[0.71875rem] text-fg-3">{t("Asked of Cloudflare at 1.1.1.1, which sees only the request itself.")}</p>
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
