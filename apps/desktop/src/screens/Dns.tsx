import clsx from "clsx";
import { Check, ChevronRight, Info, RotateCcw, RotateCw, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { Button, CopyButton, Mono, PageHeader } from "../components/ui";
import { EncryptedDns } from "./EncryptedDns";
import { t } from "../i18n";
import type { Backend, DnsPreset, DnsState, ResolverReport } from "../types";

/** WARP answers this computer's lookups from 127.0.2.2 and 127.0.2.3. */
const isWarp = (address: string) => address.startsWith("127.0.2.");

function label(report: ResolverReport): string {
  if (!report.system) return report.name;
  return isWarp(report.address) ? t("WARP's resolver") : t("This computer's resolver");
}

/**
 * Whether this computer's resolver points the first name somewhere none of the
 * public resolvers do. Big services answer from many addresses, so only a
 * complete miss counts.
 */
function divergent(reports: ResolverReport[]): ResolverReport | null {
  const system = reports.find((report) => report.system);
  const publicAddresses = new Set(
    reports.filter((report) => !report.system).flatMap((report) => report.answers[0]?.addresses ?? []),
  );
  const own = system?.answers[0]?.addresses ?? [];
  if (!system || own.length === 0 || publicAddresses.size === 0) return null;
  return own.some((address) => publicAddresses.has(address)) ? null : system;
}

export function Dns({ backend, warpOn }: { backend: Backend; warpOn: boolean }) {
  const [reports, setReports] = useState<ResolverReport[] | null>(null);
  const [running, setRunning] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [checkedAt, setCheckedAt] = useState<number | null>(null);

  async function compare() {
    setRunning(true);
    setFailure(null);
    try {
      setReports(await backend.compareResolvers());
      setCheckedAt(Date.now());
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setRunning(false);
    }
  }

  useEffect(() => {
    void compare();
  }, []);

  const sorted = reports
    ? [...reports].sort((a, b) => Number(b.system) - Number(a.system) || (a.medianMs ?? Infinity) - (b.medianMs ?? Infinity))
    : null;
  const slowest = Math.max(1, ...(reports ?? []).map((report) => report.medianMs ?? 0));
  const fastestPublic = reports
    ?.filter((report) => !report.system && report.medianMs !== null)
    .sort((a, b) => a.medianMs! - b.medianMs!)[0];
  const odd = reports ? divergent(reports) : null;
  const firstName = reports?.[0]?.answers[0]?.name ?? "tedem.dev";

  return (
    <div className="flex min-h-full flex-col px-6 pt-5 pb-6">
      <PageHeader
        title="DNS"
        description={t("Choose the DNS servers this computer uses, and compare how resolvers answer.")}
      />

      <Servers backend={backend} warpOn={warpOn} reports={reports} onChanged={() => void compare()} />

      <EncryptedDns backend={backend} warpOn={warpOn} />

      <div className="mt-7 mb-2 flex h-6 items-center justify-between">
        <h2 className="text-[12px] font-medium text-fg-3">{t("Comparison")}</h2>
        <Button size="sm" variant="ghost" onClick={() => void compare()} busy={running}>
          {!running && <RotateCw className="size-3" aria-hidden />}
          {running ? t("Comparing") : t("Compare again")}
        </Button>
      </div>

      {failure && <p className="selectable mb-4 font-mono text-[12px] text-bad">{failure}</p>}

      {odd && (
        <p className="mb-4 flex gap-2.5 rounded-lg bg-warn/8 px-3 py-2.5 text-[12.5px] text-warn">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
          <span>
            {t(
              "{resolver} sends {name} to {addresses}, an address none of the public resolvers give. That can mean the name is filtered on your network.",
              { resolver: label(odd), name: firstName, addresses: odd.answers[0].addresses.join(", ") },
            )}
          </span>
        </p>
      )}

      <div className="grid h-6 grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_48px] items-center gap-3 px-3 text-[11px] text-fg-3">
        <span />
        <span>{t("Resolver")}</span>
        <span>{t("Address")}</span>
        <span>{t("Median answer time")}</span>
        <span className="text-right">{t("Median")}</span>
        <span className="text-right">{t("Answered")}</span>
      </div>
      <ul className="overflow-hidden rounded-lg bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] [&>li+li]:border-t [&>li+li]:border-line">
        {sorted
          ? sorted.map((report) => (
              <Row
                key={report.address}
                report={report}
                slowest={slowest}
                fastest={report === fastestPublic}
                odd={report === odd}
              />
            ))
          : [0, 1, 2, 3, 4].map((row) => (
              <li key={row} className="flex h-10 items-center gap-3 px-3">
                <span className="h-2 w-28 animate-pulse rounded bg-bg-3" />
                <span className="ml-auto h-2 w-40 animate-pulse rounded bg-bg-3" />
              </li>
            ))}
      </ul>
      {checkedAt && (
        <p className="mt-2 text-right font-mono text-[11px] text-fg-3">
          {new Date(checkedAt).toLocaleTimeString()}
        </p>
      )}

      <p className="mt-auto pt-6 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Each resolver is asked directly, over plain DNS on UDP port 53, for the same five names; the expandable rows show each one. Popular names usually come from the resolver's cache, which is what browsing sees too. A local resolver such as WARP's answers from this computer, so it's always fastest. A different DNS server gets around filtering that works through DNS only; blocks that inspect traffic itself aren't affected by it.",
        )}
      </p>
    </div>
  );
}

function Row({ report, slowest, fastest, odd }: { report: ResolverReport; slowest: number; fastest: boolean; odd: boolean }) {
  const [open, setOpen] = useState(false);
  const missing = report.answers.length - report.answered;
  return (
    <li>
      <button
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="grid h-10 w-full grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_48px] items-center gap-3 px-3 text-left transition-colors hover:bg-bg-2"
      >
        <ChevronRight className={clsx("size-3.5 text-fg-3 transition-transform duration-200", open && "rotate-90")} aria-hidden />
        <span className="flex min-w-0 items-center gap-2">
          <span className="truncate text-[13px]">{label(report)}</span>
          {fastest && <span className="shrink-0 rounded bg-accent/10 px-1.5 py-px text-[10.5px] text-accent">{t("Fastest public")}</span>}
          {report.system && <span className="shrink-0 rounded bg-bg-3 px-1.5 py-px text-[10.5px] text-fg-2">{t("In use")}</span>}
        </span>
        <Mono className="truncate text-fg-3">{report.address}</Mono>
        <span className="relative h-1.5 overflow-hidden rounded-full bg-bg-2">
          {report.medianMs !== null && (
            <motion.span
              className={clsx("absolute inset-y-0 left-0 rounded-full", fastest ? "bg-accent/80" : odd ? "bg-warn/80" : "bg-fg-3/60")}
              initial={{ width: 0 }}
              animate={{ width: `${Math.max(2, (report.medianMs / slowest) * 100)}%` }}
              transition={{ type: "spring", stiffness: 220, damping: 30 }}
            />
          )}
        </span>
        <span className={clsx("text-right font-mono text-[12px] tabular", report.medianMs === null ? "text-bad" : "text-fg")}>
          {report.medianMs === null ? t("none") : `${report.medianMs.toFixed(1)} ms`}
        </span>
        <span className={clsx("text-right font-mono text-[12px] tabular", missing ? "text-warn" : "text-fg-2")}>
          {report.answered}/{report.answers.length}
        </span>
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="overflow-hidden bg-bg-0/60"
          >
            <ul className="py-1.5 pr-3 pl-[40px]">
              {report.answers.map((answer) => (
                <li key={answer.name} className="flex h-7 items-center gap-4">
                  <Mono className="w-40 shrink-0 truncate text-fg-2">{answer.name}</Mono>
                  <span className={clsx("w-16 shrink-0 text-right font-mono text-[11.5px] tabular", answer.ms === null ? "text-bad" : "text-fg-2")}>
                    {answer.ms === null ? "—" : `${answer.ms.toFixed(1)} ms`}
                  </span>
                  <span className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-fg-3">
                    {(answer.error && t(answer.error)) ??
                      (answer.rcode === 3
                        ? t("No such name")
                        : answer.addresses.length
                          ? answer.addresses.join(", ")
                          : t("No IPv4 address"))}
                  </span>
                  {answer.addresses.length > 0 && (
                    <CopyButton value={answer.addresses.join("\n")} label={t("Copy addresses")} />
                  )}
                </li>
              ))}
            </ul>
          </motion.div>
        )}
      </AnimatePresence>
    </li>
  );
}

const sameServers = (a: string[], b: string[]) => a.length === b.length && a.every((server, index) => server === b[index]);

/** "1.1.1.1, 1.0.0.1", or the network's own. */
const describeServers = (servers: string[]) => (servers.length ? servers.join(", ") : t("from your network"));

type Choice = { kind: "automatic" } | { kind: "preset"; preset: DnsPreset } | { kind: "custom"; text: string };

function serversOf(choice: Choice): string[] | null {
  if (choice.kind === "automatic") return [];
  if (choice.kind === "preset") return [...choice.preset.servers];
  const list = choice.text
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter(Boolean);
  const valid = list.length > 0 && list.length <= 4 && list.every((part) => /^[0-9a-f:.]+$/i.test(part));
  return valid ? list : null;
}

/** Which DNS servers this computer uses, a choice of others, and the way back. */
function Servers({
  backend,
  warpOn,
  reports,
  onChanged,
}: {
  backend: Backend;
  warpOn: boolean;
  reports: ResolverReport[] | null;
  onChanged(): void;
}) {
  const [state, setState] = useState<DnsState | null>(null);
  const [presets, setPresets] = useState<DnsPreset[]>([]);
  const [choice, setChoice] = useState<Choice | null>(null);
  const [busy, setBusy] = useState<"apply" | "restore" | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [flushed, setFlushed] = useState<"offer" | "busy" | "done" | null>(null);

  async function flushDns() {
    setFlushed("busy");
    setFailure(null);
    try {
      await backend.flushCaches(["dns"]);
      setFlushed("done");
    } catch (error) {
      setFailure(errorMessage(error));
      setFlushed("offer");
    }
  }

  useEffect(() => {
    backend.dnsPresets().then(setPresets, () => undefined);
    backend.dnsSettings().then(setState, (error) => setFailure(errorMessage(error)));
  }, [backend]);

  if (state && !state.supported) {
    return (
      <p className="rounded-lg bg-bg-1 px-3 py-2.5 text-[12.5px] text-fg-3">
        {t("Changing DNS servers is only supported on macOS so far. The comparison below works everywhere.")}
      </p>
    );
  }

  const current = state?.servers ?? [];
  const currentChoice: Choice | null = !state
    ? null
    : current.length === 0
      ? { kind: "automatic" }
      : (() => {
          const preset = presets.find((candidate) => sameServers([...candidate.servers], current));
          return preset ? { kind: "preset", preset } : { kind: "custom", text: current.join(", ") };
        })();
  const shown = choice ?? currentChoice;
  const wanted = shown ? serversOf(shown) : null;
  const changed = wanted !== null && !sameServers(wanted, current);
  const median = (address: string) => reports?.find((report) => report.address === address)?.medianMs ?? null;
  const key = (item: Choice | null) =>
    item === null ? "" : item.kind === "preset" ? item.preset.id : item.kind;

  async function act(kind: "apply" | "restore") {
    setBusy(kind);
    setFailure(null);
    try {
      const next = kind === "apply" && wanted ? await backend.setDns(wanted) : await backend.restoreDns();
      setState(next);
      setChoice(null);
      setFlushed("offer");
      onChanged();
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(null);
    }
  }

  const tiles: { id: string; title: string; detail: string; address?: boolean; hint?: string; measured?: number | null; choice: Choice }[] = [
    { id: "automatic", title: t("Automatic"), detail: t("Network's own"), choice: { kind: "automatic" } },
    ...presets.map((preset) => ({
      id: preset.id,
      title: preset.name,
      detail: preset.servers[0],
      address: true,
      hint: `${t(preset.note)}. ${preset.servers.join(", ")}`,
      measured: median(preset.servers[0]),
      choice: { kind: "preset", preset } as Choice,
    })),
    {
      id: "custom",
      title: t("Custom"),
      detail: t("Any address"),
      choice: { kind: "custom", text: shown?.kind === "custom" ? shown.text : "" },
    },
  ];

  return (
    <section aria-labelledby="servers-label">
      <div className="mb-2 flex h-6 items-center justify-between gap-3">
        <h2 id="servers-label" className="text-[12px] font-medium text-fg-3">
          {t("DNS servers")}{" "}
          {state?.service && <span className="text-fg-3">{t("for {service}", { service: state.service })}</span>}
        </h2>
        <span className="truncate text-[12px] text-fg-3">
          {t("In use:")} <span className="font-mono text-fg-2">{state ? describeServers(current) : "..."}</span>
        </span>
      </div>

      <div role="radiogroup" aria-labelledby="servers-label" className="grid grid-cols-3 gap-1.5 lg:grid-cols-6">
        {tiles.map((tile) => {
          const on = key(shown) === tile.id;
          const inUse = key(currentChoice) === tile.id;
          return (
            <button
              key={tile.id}
              role="radio"
              aria-checked={on}
              title={tile.hint}
              disabled={!state || busy !== null}
              onClick={() => setChoice(tile.choice)}
              className={clsx(
                "relative flex min-w-0 flex-col items-start rounded-lg px-3 py-2.5 text-left transition-[background-color,box-shadow] duration-150 disabled:opacity-60",
                on
                  ? "bg-bg-3 shadow-[inset_0_0_0_1px_rgb(139_157_255/0.55)]"
                  : "bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] hover:bg-bg-2",
              )}
            >
              <span className="flex w-full items-center justify-between gap-1">
                <span className="truncate text-[13px]">{tile.title}</span>
                {inUse && <Check className="size-3.5 shrink-0 text-ok" aria-label={t("In use")} />}
              </span>
              <span className={clsx("mt-0.5 w-full truncate text-[11px] text-fg-3", tile.address ? "font-mono" : "font-sans")}>
                {tile.detail}
              </span>
              <span className="mt-1.5 h-4 font-mono text-[11px] text-fg-2 tabular">
                {tile.measured != null ? `${tile.measured.toFixed(0)} ms` : ""}
              </span>
            </button>
          );
        })}
      </div>

      {shown?.kind === "custom" && (
        <input
          value={shown.text}
          onChange={(event) => setChoice({ kind: "custom", text: event.target.value })}
          placeholder={t("Up to four addresses, such as 1.1.1.1, 9.9.9.9")}
          aria-label={t("Custom DNS servers")}
          spellCheck={false}
          className="mt-2 h-8 w-full rounded-md bg-bg-1 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:font-sans placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
        />
      )}

      {warpOn && (
        <p className="mt-3 flex gap-2 text-[12px] text-fg-3">
          <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("WARP is on and answers DNS itself, so these servers take effect once WARP is off.")}
        </p>
      )}

      {failure && <p className="selectable mt-3 font-mono text-[12px] text-bad">{failure}</p>}

      <div className="mt-3 flex min-h-8 items-center gap-2">
        <Button
          variant="primary"
          disabled={!changed || busy !== null}
          busy={busy === "apply"}
          onClick={() => void act("apply")}
        >
          {wanted && wanted.length === 0 ? t("Use automatic") : t("Use these servers")}
        </Button>
        {choice && (
          <Button variant="ghost" onClick={() => setChoice(null)} disabled={busy !== null}>
            {t("Cancel")}
          </Button>
        )}
        <span className="min-w-0 flex-1 text-[12px] text-fg-3">
          {changed ? (
            t("macOS may ask for your password.")
          ) : flushed === "done" ? (
            <span className="text-ok">{t("DNS cache cleared")}</span>
          ) : flushed ? (
            <>
              {t("Names this computer already looked up stay cached.")}{" "}
              <button
                className="text-fg-2 underline decoration-line-2 underline-offset-2 hover:text-fg disabled:opacity-60"
                disabled={flushed === "busy"}
                onClick={() => void flushDns()}
              >
                {flushed === "busy" ? t("Clearing...") : t("Clear the DNS cache")}
              </button>
            </>
          ) : (
            ""
          )}
        </span>
        {state?.saved && (
          <Button onClick={() => void act("restore")} busy={busy === "restore"} disabled={busy !== null}>
            {busy !== "restore" && <RotateCcw className="size-3.5" aria-hidden />}
            {t("Restore {servers}", { servers: describeServers(state.saved.servers) })}
          </Button>
        )}
      </div>
      {state?.saved && (
        <p className="mt-2 text-[11.5px] text-fg-3">
          {t(
            "Netwend changed the DNS servers of {service}. Restore puts back what was there before, even after a restart.",
            { service: state.saved.service },
          )}
        </p>
      )}
    </section>
  );
}
