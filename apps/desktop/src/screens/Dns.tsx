import clsx from "clsx";
import { Check, Info, RotateCcw, RotateCw, TriangleAlert } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { Notice } from "../components/Notice";
import { Disclosure } from "../components/rows";
import { Button, CopyButton, CopyReport, Mono, monoInputClass, PageHeader, radioKeys, Tooltip } from "../components/ui";
import { answerText, divergent, dnsText, publicMedian, resolverKey, resolverLabel, sameServers, serversOf, type ServerChoice } from "../dns";
import { clock, ms } from "../format";
import { fromBackend, t } from "../i18n";
import { useKept } from "../kept";
import { rich } from "../rich";
import type { Backend, DnsPreset, DnsState, ResolverReport } from "../types";
import { ClearCaches } from "./dns/ClearCaches";
import { EncryptedDns } from "./dns/EncryptedDns";

type Choice = ServerChoice;

export function Dns({ backend, warpOn }: { backend: Backend; warpOn: boolean }) {
  const [reports, setReports] = useKept<ResolverReport[] | null>("dns.reports", null);
  const [running, setRunning] = useKept("dns.running", false);
  const [failure, setFailure] = useKept<string | null>("dns.failure", null);
  const [checkedAt, setCheckedAt] = useKept<number | null>("dns.checkedAt", null);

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

  // The first time only: What was measured stays while the app is open.
  useEffect(() => {
    if (!reports && !running) void compare();
  }, []);

  const sorted = reports
    ? [...reports].sort((a, b) => Number(b.system) - Number(a.system) || (a.medianMs ?? Infinity) - (b.medianMs ?? Infinity))
    : null;
  const slowest = Math.max(1, ...(reports ?? []).map((report) => report.medianMs ?? 0));
  const fastestPublic = reports
    ?.filter((report) => !report.system && report.medianMs !== null)
    .sort((a, b) => a.medianMs! - b.medianMs!)[0];
  const odd = reports ? divergent(reports) : null;

  return (
    <div className="flex min-h-full flex-col px-6 pt-5 pb-6">
      <PageHeader
        title="DNS"
        description={t("Choose the DNS servers this computer uses, and compare how resolvers answer.")}
      />

      <Servers backend={backend} warpOn={warpOn} reports={reports} onChanged={() => void compare()} />

      <EncryptedDns backend={backend} warpOn={warpOn} />

      <div className="mt-7 mb-2 flex h-6 items-center justify-between">
        <h2 className="text-[0.75rem] font-medium text-fg-3">{t("Comparison")}</h2>
        <span className="flex items-center gap-1.5">
          {sorted && checkedAt && <CopyReport text={() => dnsText(sorted, checkedAt)} />}
          <Button size="sm" variant="ghost" onClick={() => void compare()} busy={running}>
            {!running && <RotateCw className="size-3" aria-hidden />}
            {running ? t("Comparing") : t("Compare again")}
          </Button>
        </span>
      </div>

      {failure && (
        <p role="alert" className="selectable mb-4 text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}

      {odd && (
        <p role="status" className="selectable mb-4 flex gap-2.5 rounded-lg bg-warn/8 px-3 py-2.5 text-[0.78125rem] text-warn">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
          <span>
            {t(
              "{resolver} sends {name} to {addresses}, an address none of the public resolvers give. That can mean the name is filtered on your network.",
              { resolver: resolverLabel(odd), name: odd.answers[0].name, addresses: odd.answers[0].addresses.join(", ") },
            )}
          </span>
        </p>
      )}

      <div className="grid h-6 grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_48px] items-center gap-3 px-3 text-[0.6875rem] text-fg-3">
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
                key={resolverKey(report)}
                report={report}
                slowest={slowest}
                fastest={report === fastestPublic}
                odd={report === odd}
              />
            ))
          : failure
            ? null
            : [0, 1, 2, 3, 4].map((row) => (
                <li key={row} className="flex h-10 items-center gap-3 px-3">
                  <span className="h-2 w-28 animate-pulse rounded bg-bg-3" />
                  <span className="ml-auto h-2 w-40 animate-pulse rounded bg-bg-3" />
                </li>
              ))}
      </ul>
      {checkedAt && (
        <p className="mt-2 text-right font-mono text-[0.6875rem] text-fg-3">
          {clock(checkedAt)}
        </p>
      )}

      <div className="mt-7">
        <ClearCaches backend={backend} />
      </div>

      <p className="mt-auto pt-6 text-[0.71875rem] leading-relaxed text-fg-3">
        {t(
          "Each resolver is asked directly, over plain DNS on UDP port 53, for the same five names; the expandable rows show each one. Popular names usually come from the resolver's cache, which is what browsing sees too. A local resolver such as WARP's answers from this computer, so it's always fastest. A different DNS server gets around filtering that works through DNS only; blocks that inspect traffic itself aren't affected by it.",
        )}
      </p>
    </div>
  );
}

function Row({ report, slowest, fastest, odd }: { report: ResolverReport; slowest: number; fastest: boolean; odd: boolean }) {
  const missing = report.answers.length - report.answered;
  return (
    <li>
      <Disclosure
        className="grid grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_48px]"
        summary={
          <>
            <span className="flex min-w-0 items-center gap-2">
              <span className="truncate text-[0.8125rem]">{resolverLabel(report)}</span>
              {fastest && <span className="shrink-0 rounded bg-accent/10 px-1.5 py-px text-[0.65625rem] text-accent">{t("Fastest public")}</span>}
              {report.system && <span className="shrink-0 rounded bg-bg-3 px-1.5 py-px text-[0.65625rem] text-fg-2">{t("In use")}</span>}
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
            <span className={clsx("text-right font-mono text-[0.75rem] tabular", report.medianMs === null ? "text-bad" : "text-fg")}>
              {report.medianMs === null ? t("none") : ms(report.medianMs, 1)}
            </span>
            <span className={clsx("text-right font-mono text-[0.75rem] tabular", missing ? "text-warn" : "text-fg-2")}>
              {report.answered}/{report.answers.length}
            </span>
          </>
        }
      >
        <ul className="py-1.5 pr-3 pl-[40px]">
          {report.answers.map((answer) => (
            <li key={answer.name} className="flex h-7 items-center gap-4">
              <Mono className="w-40 shrink-0 truncate text-fg-2">{answer.name}</Mono>
              <span className={clsx("selectable w-16 shrink-0 text-right font-mono text-[0.71875rem] tabular", answer.ms === null ? "text-bad" : "text-fg-2")}>
                {answer.ms === null ? "—" : ms(answer.ms, 1)}
              </span>
              <span className="selectable min-w-0 flex-1 truncate font-mono text-[0.71875rem] text-fg-3">{answerText(answer)}</span>
              {answer.addresses.length > 0 && <CopyButton value={answer.addresses.join("\n")} label={t("Copy addresses")} />}
            </li>
          ))}
        </ul>
      </Disclosure>
    </li>
  );
}

/** "1.1.1.1, 1.0.0.1", or the network's own. */
const describeServers = (servers: string[]) => (servers.length ? servers.join(", ") : t("from your network"));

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

  // What couldn't be put back stays in view until the servers change again.
  const [warning, setWarning] = useKept<string | null>("dns.warning", null);
  const [unread, setUnread] = useState(false);
  const read = () => {
    setUnread(false);
    setFailure(null);
    backend.dnsPresets().then(setPresets, () => undefined);
    backend.dnsSettings().then(
      (next) => {
        setState(next);
        if (next.warning) setWarning(next.warning);
      },
      (error) => {
        setFailure(errorMessage(error));
        setUnread(true);
      },
    );
  };
  useEffect(read, [backend]);

  if (state && !state.supported) {
    return (
      <p className="rounded-lg bg-bg-1 px-3 py-2.5 text-[0.78125rem] text-fg-3">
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
  const key = (item: Choice | null) =>
    item === null ? "" : item.kind === "preset" ? item.preset.id : item.kind;

  async function act(kind: "apply" | "restore") {
    setBusy(kind);
    setFailure(null);
    try {
      const next = kind === "apply" && wanted ? await backend.setDns(wanted) : await backend.restoreDns();
      setState(next);
      setWarning(next.warning ?? null);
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
      hint: `${fromBackend(preset.note)} (${preset.servers.join(", ")})`,
      measured: publicMedian(reports, preset.servers[0]),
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
        <h2 id="servers-label" className="text-[0.75rem] font-medium text-fg-3">
          {state?.service ? t("DNS servers for {service}", { service: state.service }) : t("DNS servers")}
        </h2>
        <span className="truncate text-[0.75rem] text-fg-3">
          {rich("In use: {servers}", { servers: <span className="selectable font-mono text-fg-2">{state ? describeServers(current) : "..."}</span> })}
        </span>
      </div>

      <div role="radiogroup" aria-labelledby="servers-label" onKeyDown={radioKeys} className="grid grid-cols-3 gap-1.5 lg:grid-cols-6">
        {tiles.map((tile, index) => {
          const on = key(shown) === tile.id;
          const inUse = key(currentChoice) === tile.id;
          const button = (
            <button
              type="button"
              role="radio"
              aria-checked={on}
              tabIndex={on || (shown === null && index === 0) ? 0 : -1}
              disabled={!state || busy !== null}
              onClick={() => setChoice(tile.choice)}
              className={clsx(
                "relative flex w-full min-w-0 flex-col items-start rounded-lg px-3 py-2.5 text-left transition-[background-color,box-shadow] duration-150 disabled:opacity-60",
                on
                  ? "bg-bg-3 shadow-[inset_0_0_0_1px_var(--color-focus)]"
                  : "bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] hover:bg-bg-2",
              )}
            >
              <span className="flex w-full items-center justify-between gap-1">
                <span className="truncate text-[0.8125rem]">{tile.title}</span>
                {inUse && <Check className="size-3.5 shrink-0 text-ok" aria-label={t("In use")} />}
              </span>
              <span className={clsx("mt-0.5 w-full truncate text-[0.6875rem] text-fg-3", tile.address ? "font-mono" : "font-sans")}>
                {tile.detail}
              </span>
              <span className="mt-1.5 h-4 font-mono text-[0.6875rem] text-fg-2 tabular">
                {tile.measured != null ? ms(tile.measured) : ""}
              </span>
            </button>
          );
          return tile.hint ? (
            <Tooltip key={tile.id} text={tile.hint} className="flex min-w-0">
              {button}
            </Tooltip>
          ) : (
            <span key={tile.id} className="flex min-w-0">
              {button}
            </span>
          );
        })}
      </div>

      {shown?.kind === "custom" && (
        <input
          value={shown.text}
          onChange={(event) => setChoice({ kind: "custom", text: event.target.value })}
          placeholder={t("Up to four addresses, such as 1.1.1.1, 9.9.9.9")}
          aria-label={t("Custom DNS servers")}
          aria-invalid={shown.text.trim() !== "" && wanted === null}
          spellCheck={false}
          autoCapitalize="off"
          className={clsx(monoInputClass, "mt-2 w-full bg-bg-1 px-2.5")}
        />
      )}

      {warpOn && (
        <p className="mt-3 flex gap-2 text-[0.75rem] text-fg-3">
          <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("WARP is on and answers DNS itself, so these servers take effect once WARP is off.")}
        </p>
      )}

      {failure && (
        <p role="alert" className="selectable mt-3 flex flex-wrap items-center gap-2 text-[0.75rem] text-bad">
          {fromBackend(failure)}
          {unread && (
            <Button size="sm" onClick={read}>
              {t("Try again")}
            </Button>
          )}
        </p>
      )}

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
        <span className="min-w-0 flex-1 text-[0.75rem] text-fg-3">
          {changed ? (
            t("The system may ask for your password.")
          ) : flushed === "done" ? (
            <span className="text-ok" role="status">{t("DNS cache cleared")}</span>
          ) : flushed ? (
            <>
              {t("Names this computer already looked up stay cached.")}{" "}
              <button
                type="button"
                className="rounded-sm text-fg-2 underline decoration-line-2 underline-offset-2 hover:text-fg disabled:opacity-60"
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
      {warning && (
        <div className="mt-3">
          <Notice messages={[warning]} />
        </div>
      )}
      {state?.saved && (
        <p className="mt-2 text-[0.71875rem] text-fg-3">
          {t(
            "Netwend changed the DNS servers of {service}. Restore puts back what was there before, even after a restart.",
            { service: state.saved.service },
          )}
        </p>
      )}
    </section>
  );
}
