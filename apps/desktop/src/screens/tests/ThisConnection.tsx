import clsx from "clsx";
import { RotateCw } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { Button, CopyButton, Lead, Mono, SectionLabel } from "../../components/ui";
import { ms, num } from "../../format";
import { useNetwork, type Through } from "../../hooks/useNetwork";
import { fromBackend, language, t } from "../../i18n";
import { platform } from "../../platform";
import { rich } from "../../rich";
import type { Backend, NetworkReport, PublicInfo } from "../../types";

/** The kind of connection, as the backend names it: "Wi-Fi", "Ethernet", or "Network". */
export function kindName(kind: string): string {
  return kind === "Ethernet" ? t("Ethernet") : kind === "Network" ? t("Network") : kind;
}

/** What this computer's connection is made of, and how it looks from outside. */
export function ThisConnection({ backend, through }: { backend: Backend; through: Through }) {
  const { report, publicInfo, routed, loading, asking, failure, read, ask } = useNetwork(backend, through);

  // The first time only: What was read stays while the app is open. Another
  // route is another address, and a route that is off leaves the own one.
  useEffect(() => {
    if (loading) return;
    if (!report || (!through && !publicInfo)) void read();
    else if (through === "tunnel" && !routed && !asking) void ask();
  }, [through]);

  return (
    <div className="flex flex-col gap-7">
      {failure && (
        <p role="alert" className="selectable text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}
      {(report || !failure) && <Connection report={report} info={publicInfo} loading={loading} onRead={() => void read()} />}
      {through ? (
        <SeenThroughRoute through={through} info={routed} own={publicInfo} asking={asking} onAsk={() => void ask()} />
      ) : (
        (publicInfo || !failure) && <SeenFromOutside info={publicInfo} />
      )}
    </div>
  );
}

function Facts({ children }: { children: ReactNode }) {
  return <dl className="card px-5 [&>*+*]:border-t [&>*+*]:border-line">{children}</dl>;
}

function Fact({ label, children, copy }: { label: string; children: ReactNode; copy?: string }) {
  return (
    <div className="flex min-h-12 items-center justify-between gap-6 py-2">
      <dt className="shrink-0 text-[0.875rem]">{label}</dt>
      <div className="flex min-w-0 items-center gap-1.5">
        <dd className="selectable flex min-w-0 flex-wrap items-center justify-end gap-x-2 text-right text-[0.875rem] text-fg-2">{children}</dd>
        {copy && <CopyButton value={copy} label={t("Copy: {term}", { term: label })} />}
      </div>
    </div>
  );
}

function Placeholder({ rows }: { rows: number }) {
  return (
    <Facts>
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className="flex h-12 items-center justify-between">
          <span className="h-2.5 w-24 rounded-full bg-bg-3" />
          <span className="h-2.5 w-36 rounded-full bg-bg-3" />
        </div>
      ))}
    </Facts>
  );
}

/** The way out as stops on one line: this computer, the router, a tunnel where there is one, and the internet. */
function Steps({ report, info, tunnel }: { report: NetworkReport; info: PublicInfo | null; tunnel: string | null }) {
  const { network, router } = report;
  const steps: { name: string; detail: string }[] = [
    { name: t("This computer"), detail: network.interface?.ipv4 ?? "—" },
    { name: t("Router"), detail: router?.stats ? ms(router.stats.avgMs, 1) : (network.gateway ?? "—") },
    ...(tunnel ? [{ name: tunnel, detail: t("Tunnel") }] : []),
    { name: t("Internet"), detail: info?.ip ?? "—" },
  ];
  return (
    <ol className="my-7 flex">
      {steps.map(({ name, detail }, index) => (
        <li key={name} className="min-w-0 flex-1 text-center">
          <span aria-hidden className="relative flex h-3 items-center justify-center">
            <span className={clsx("absolute h-[3px] bg-accent", index === 0 ? "right-0 left-1/2" : index === steps.length - 1 ? "right-1/2 left-0" : "inset-x-0")} />
            <span className="relative size-3 rounded-full border-2 border-bg-0 bg-accent shadow-[0_0_0_2px_var(--color-accent)]" />
          </span>
          <span className="mt-3 block truncate px-2 text-[0.875rem] font-medium">{name}</span>
          <span className="selectable block truncate px-2 text-[0.8125rem] text-fg-3 tabular">{detail}</span>
        </li>
      ))}
    </ol>
  );
}

function Connection({ report, info, loading, onRead }: { report: NetworkReport | null; info: PublicInfo | null; loading: boolean; onRead(): void }) {
  const again = (
    <Button onClick={onRead} disabled={loading}>
      <RotateCw className={clsx("size-3.5", loading && "animate-spin")} aria-hidden />
      {loading ? t("Reading") : t("Read again")}
    </Button>
  );
  const lead = (title: string) => (
    <Lead over={<h2>{t("This connection")}</h2>} title={title}>
      {again}
    </Lead>
  );
  if (!report) {
    return (
      <section>
        {lead("...")}
        <div className="mt-7">
          <Placeholder rows={6} />
        </div>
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
        {lead("—")}
        <p className="mt-4 text-[0.8125rem] text-fg-3">{t("Netwend can't read the connection on this system yet.")}</p>
      </section>
    );
  }

  return (
    <section>
      {lead(network.interface ? kindName(network.interface.kind) : "—")}
      {network.error && !network.interface ? (
        <p role="alert" className="selectable mt-5 rounded-xl bg-warn/8 px-4 py-3 text-[0.8125rem] text-warn">
          {fromBackend(network.error)}
        </p>
      ) : (
        <>
        <Steps report={report} info={info} tunnel={viaTunnel ? (warpTunnel ? "Cloudflare WARP" : t("A VPN tunnel")) : null} />
        <Facts>
          {network.interface && (
            <Fact label={t("Connection")}>
              {kindName(network.interface.kind)}
              <Mono className="text-fg-3">{network.interface.name}</Mono>
            </Fact>
          )}
          {network.interface?.ipv4 && (
            <Fact label={t("Address")} copy={network.interface.ipv4}>
              <Mono className="!text-[0.875rem]">
                {network.interface.ipv4}
                {network.interface.prefix !== null && <span className="text-fg-3">/{network.interface.prefix}</span>}
              </Mono>
              {network.interface.ipv6 && <span className="text-[0.75rem] text-fg-3">{t("and IPv6")}</span>}
            </Fact>
          )}
          {network.gateway && (
            <Fact label={t("Router")} copy={network.gateway}>
              <Mono className="!text-[0.875rem]">{network.gateway}</Mono>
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
              <Mono className="break-words text-fg">{network.dns.join(", ")}</Mono>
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
              {warpTunnel ? "Cloudflare WARP" : t("A VPN tunnel")}
              <Mono className="text-fg-3">
                {tunnel.name}
                {tunnel.mtu !== null && `, MTU ${tunnel.mtu}`}
              </Mono>
            </Fact>
          )}
        </Facts>
        </>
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
        time: <span className={clsx("tabular", tone)}>{ms(avgMs, 1)}</span>,
        jitter: num(jitterMs, 1),
        received: router.received,
        sent: router.sent,
      })}
    </span>
  );
}

/** With a route on, websites see its address, and what goes past it shows the user's own. */
function SeenThroughRoute({ through, info, own, asking, onAsk }: { through: "tor" | "tunnel"; info: PublicInfo | null; own: PublicInfo | null; asking: boolean; onAsk(): void }) {
  const address = (seen: PublicInfo) => (
    <>
      <Mono className="!text-[0.875rem]">{seen.ip}</Mono>
      {seen.country && <span className="text-[0.75rem] text-fg-3">{countryName(seen.country)}</span>}
    </>
  );
  return (
    <section>
      <SectionLabel
        aside={
          <Button size="sm" onClick={onAsk} busy={asking}>
            {asking ? t("Asking") : info ? t("Ask again") : t("Ask")}
          </Button>
        }
      >
        {t("Seen from the internet")}
      </SectionLabel>
      <Facts>
        <Fact label={through === "tor" ? t("Through Tor") : t("Through Netwend Tunnel")} copy={info?.ip ?? undefined}>
          {info?.ip ? address(info) : info?.error ? <span role="alert">{fromBackend(info.error)}</span> : asking ? "..." : t("Not asked yet")}
        </Fact>
        {own?.ip && (
          <Fact label={t("Your own connection")} copy={own.ip}>
            {address(own)}
          </Fact>
        )}
      </Facts>
      <p className="mt-2 text-[0.75rem] leading-relaxed text-fg-3">
        {t("Websites in your browser see the address of the route. Voice, and apps that ignore the system's proxy, still show your own.")}{" "}
        {through === "tor" ? t("Asking sends one request to Cloudflare through Tor.") : t("Asked of Cloudflare at 1.1.1.1, which sees only the request itself.")}
      </p>
    </section>
  );
}

function SeenFromOutside({ info }: { info: PublicInfo | null }) {
  return (
    <section>
      <SectionLabel>{t("Seen from the internet")}</SectionLabel>
      {!info ? (
        <Placeholder rows={3} />
      ) : info.error ? (
        <p role="alert" className="selectable card px-5 py-3.5 text-[0.8125rem] text-fg-2">
          {fromBackend(info.error)}
        </p>
      ) : (
        <Facts>
          {info.ip && (
            <Fact label={t("Public address")} copy={info.ip}>
              <Mono className="!text-[0.875rem]">{info.ip}</Mono>
            </Fact>
          )}
          {info.country && <Fact label={t("Placed in")}>{countryName(info.country)}</Fact>}
          {info.colo && (
            <Fact label={t("Cloudflare site")}>
              <Mono className="!text-[0.875rem]">{info.colo}</Mono>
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
      <p className="mt-2 text-[0.75rem] text-fg-3">{t("Asked of Cloudflare at 1.1.1.1, which sees only the request itself.")}</p>
    </section>
  );
}

export function countryName(code: string) {
  try {
    return new Intl.DisplayNames([language()], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}
