import clsx from "clsx";
import { Check, Info, Lock, LockOpen, RotateCcw, RotateCw, TriangleAlert } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { EncryptDnsDialog } from "../components/EncryptDnsDialog";
import { Failure } from "../components/Failure";
import { Notice } from "../components/Notice";
import { Disclosure } from "../components/rows";
import { Button, CopyButton, CopyReport, Mono, inputClass, Lead, Page, radioKeys, SectionLabel, Tooltip } from "../components/ui";
import { answerText, asksEncryption, canDecrypt, divergent, dnsText, inUse, publicMedian, resolverKey, resolverLabel, serversOf, type ServerChoice } from "../dns";
import { clock, ms } from "../format";
import { fromBackend, t } from "../i18n";
import { useKept } from "../kept";
import { platform } from "../platform";
import { rich } from "../rich";
import type { Backend, DnsPreset, DnsState, DohResult, EncryptedDnsState, ResolverReport } from "../types";
import { BrowserCookies } from "./dns/BrowserCookies";
import { ClearCaches } from "./dns/ClearCaches";
import { EncryptedDns, type Chosen } from "./dns/EncryptedDns";

type Choice = ServerChoice;

export function Dns({ backend, warpOn }: { backend: Backend; warpOn: boolean }) {
  const [reports, setReports] = useKept<ResolverReport[] | null>("dns.reports", null);
  const [running, setRunning] = useKept("dns.running", false);
  const [failure, setFailure] = useKept<string | null>("dns.failure", null);
  const [checkedAt, setCheckedAt] = useKept<number | null>("dns.checkedAt", null);
  const [profile, setProfile] = useState<EncryptedDnsState | null>(null);
  // The provider just chosen above. Its profile, on macOS, is the other half.
  const [chosen, setChosen] = useState<Chosen | null>(null);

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
    <Page title="DNS">
      <Servers
        backend={backend}
        warpOn={warpOn}
        reports={reports}
        profile={profile}
        onChanged={(next) => {
          void compare();
          setChosen(next);
        }}
      />

      <EncryptedDns backend={backend} warpOn={warpOn} state={profile} setState={setProfile} chosen={chosen} />

      <div className="mt-9">
        <SectionLabel
          aside={
            <span className="flex items-center gap-1.5">
              {sorted && checkedAt && <CopyReport text={() => dnsText(sorted, checkedAt)} />}
              <Button size="sm" variant="ghost" onClick={() => void compare()} busy={running}>
                {!running && <RotateCw className="size-3" aria-hidden />}
                {running ? t("Comparing") : t("Compare again")}
              </Button>
            </span>
          }
        >
          {t("Comparison")}
        </SectionLabel>
      </div>

      {failure && (
        <p role="alert" className="selectable mb-4 text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}

      {odd && (
        <p role="status" className="selectable mb-4 flex gap-2.5 rounded-lg bg-warn/8 px-3 py-2.5 text-[0.8125rem] text-warn">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
          <span>
            {t(
              "{resolver} sends {name} to {addresses}, an address none of the public resolvers give. That can mean the name is filtered on your network.",
              { resolver: resolverLabel(odd), name: odd.answers[0].name, addresses: odd.answers[0].addresses.join(", ") },
            )}
          </span>
        </p>
      )}

      <div className="grid h-7 grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_56px] items-center gap-3 px-5 text-[0.75rem] text-fg-3">
        <span />
        <span>{t("Resolver")}</span>
        <span>{t("Address")}</span>
        <span>{t("Median answer time")}</span>
        <span className="text-right">{t("Median")}</span>
        <span className="text-right">{t("Answered")}</span>
      </div>
      <ul className="card overflow-hidden [&>li+li]:border-t [&>li+li]:border-line">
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
                <li key={row} className="flex h-11 items-center gap-3 px-4">
                  <span className="h-2 w-28 rounded bg-bg-3" />
                  <span className="ml-auto h-2 w-40 rounded bg-bg-3" />
                </li>
              ))}
      </ul>
      {checkedAt && (
        <p className="mt-2 text-right tabular text-[0.6875rem] text-fg-3">
          {clock(checkedAt)}
        </p>
      )}

      <div className="mt-9">
        <ClearCaches backend={backend} />
      </div>

      <BrowserCookies backend={backend} />

      <p className="mt-auto pt-6 text-[0.75rem] leading-relaxed text-fg-3">
        {t(
          "Each resolver is asked directly, over plain DNS on UDP port 53, for the same five names; the expandable rows show each one. Popular names usually come from the resolver's cache, which is what browsing sees too. A local resolver such as WARP's answers from this computer, so it's always fastest. A different DNS server gets around filtering that works through DNS only; blocks that inspect traffic itself aren't affected by it.",
        )}
      </p>
    </Page>
  );
}

function Row({ report, slowest, fastest, odd }: { report: ResolverReport; slowest: number; fastest: boolean; odd: boolean }) {
  const missing = report.answers.length - report.answered;
  return (
    <li>
      <Disclosure
        className="grid grid-cols-[16px_minmax(0,1.2fr)_112px_minmax(0,1fr)_64px_56px]"
        summary={
          <>
            <span className="min-w-0 leading-snug">
              <span className="block text-[0.875rem] font-medium">{resolverLabel(report)}</span>
              {fastest && <span className="block text-[0.75rem] text-accent">{t("Fastest public")}</span>}
              {report.system && <span className="block text-[0.75rem] text-fg-2">{t("In use")}</span>}
            </span>
            <Mono className="truncate text-fg-3">{report.address}</Mono>
            <span className="relative h-1.5 overflow-hidden rounded-full bg-bg-3">
              {report.medianMs !== null && (
                <motion.span
                  className={clsx("absolute inset-y-0 left-0 rounded-full", fastest ? "bg-accent" : odd ? "bg-warn" : "bg-fg-3/70")}
                  initial={{ width: 0 }}
                  animate={{ width: `${Math.max(2, (report.medianMs / slowest) * 100)}%` }}
                  transition={{ type: "spring", stiffness: 220, damping: 30 }}
                />
              )}
            </span>
            <span className={clsx("text-right  text-[0.75rem] tabular", report.medianMs === null ? "text-bad" : "text-fg")}>
              {report.medianMs === null ? t("none") : ms(report.medianMs, 1)}
            </span>
            <span className={clsx("text-right  text-[0.75rem] tabular", missing ? "text-warn" : "text-fg-2")}>
              {report.answered}/{report.answers.length}
            </span>
          </>
        }
      >
        <ul className="py-2 pr-4 pl-11">
          {report.answers.map((answer) => (
            <li key={answer.name} className="flex h-7 items-center gap-4">
              <Mono className="w-40 shrink-0 truncate text-fg-2">{answer.name}</Mono>
              <span className={clsx("selectable w-16 shrink-0 text-right  text-[0.75rem] tabular", answer.ms === null ? "text-bad" : "text-fg-2")}>
                {answer.ms === null ? "—" : ms(answer.ms, 1)}
              </span>
              <span className="selectable min-w-0 flex-1 truncate tabular text-[0.75rem] text-fg-3">{answerText(answer)}</span>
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
  profile,
  onChanged,
}: {
  backend: Backend;
  warpOn: boolean;
  reports: ResolverReport[] | null;
  profile: EncryptedDnsState | null;
  /** With the preset that was set, if it was one. */
  onChanged(chosen: Chosen | null): void;
}) {
  const [state, setState] = useState<DnsState | null>(null);
  const [presets, setPresets] = useState<DnsPreset[]>([]);
  const [choice, setChoice] = useState<Choice | null>(null);
  const [busy, setBusy] = useState<"apply" | "encrypt" | "decrypt" | "restore" | null>(null);
  const [asking, setAsking] = useState(false);
  const [doh] = useKept<Record<string, DohResult> | null>("doh.results", null);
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
      <p className="rounded-lg bg-bg-1 px-3 py-2.5 text-[0.8125rem] text-fg-3">
        {t("Changing DNS servers is only supported on macOS and Windows so far. The comparison below works everywhere.")}
      </p>
    );
  }

  const current = state?.servers ?? [];
  const currentChoice: Choice | null = !state
    ? null
    : current.length === 0
      ? { kind: "automatic" }
      : (() => {
          const preset = presets.find((candidate) => inUse(candidate.servers, state));
          return preset ? { kind: "preset", preset } : { kind: "custom", text: current.join(", ") };
        })();
  const shown = choice ?? currentChoice;
  const wanted = shown ? serversOf(shown) : null;
  const changed = state !== null && wanted !== null && !inUse(wanted, state);
  // macOS asks the provider of Netwend's profile, whatever servers are set.
  const instead =
    profile?.installed && !(currentChoice?.kind === "preset" && currentChoice.preset.id === profile.installed)
      ? (presets.find((preset) => preset.id === profile.installed)?.name ?? t("the chosen provider"))
      : null;
  const key = (item: Choice | null) =>
    item === null ? "" : item.kind === "preset" ? item.preset.id : item.kind;

  function apply() {
    const open =
      state !== null &&
      shown !== null &&
      wanted !== null &&
      asksEncryption(platform(), shown, wanted, state, profile, (id) => doh?.[id]?.ms === null);
    if (open) setAsking(true);
    // Without a question, a provider that can't be reached over HTTPS is still told of.
    else void act("apply", platform() === "macos");
  }

  async function act(kind: "apply" | "encrypt" | "decrypt" | "restore", encrypt = true) {
    const chosen = kind === "apply" && shown?.kind === "preset" ? { id: shown.preset.id, encrypt } : null;
    setAsking(false);
    setBusy(kind);
    setFailure(null);
    try {
      const next =
        kind === "apply" && wanted
          ? await backend.setDns(wanted, encrypt)
          : kind === "encrypt" || kind === "decrypt"
            ? await backend.setDns(current, kind === "encrypt")
            : await backend.restoreDns();
      setState(next);
      setWarning(next.warning ?? null);
      setChoice(null);
      setFlushed("offer");
      onChanged(chosen);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(null);
    }
  }

  const tiles: { id: string; title: string; detail: string; hint?: string; measured?: number | null; choice: Choice }[] = [
    { id: "automatic", title: t("Automatic"), detail: t("Network's own"), choice: { kind: "automatic" } },
    ...presets.map((preset) => ({
      id: preset.id,
      title: preset.name,
      detail: preset.servers[0],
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
      <Lead
        over={<h2 id="servers-label">{state?.service ? t("DNS servers for {service}", { service: state.service }) : t("DNS servers")}</h2>}
        title={tiles.find((tile) => tile.id === key(currentChoice))?.title ?? "..."}
        under={rich("In use: {servers}", { servers: <span className="selectable tabular">{state ? describeServers(current) : "..."}</span> })}
      />

      <div role="radiogroup" aria-labelledby="servers-label" onKeyDown={radioKeys} className="card mt-6 overflow-hidden [&>*+*]:border-t [&>*+*]:border-line">
        {tiles.map((tile, index) => {
          const on = key(shown) === tile.id;
          const button = (
            <button
              type="button"
              role="radio"
              aria-checked={on}
              tabIndex={on || (shown === null && index === 0) ? 0 : -1}
              disabled={!state || busy !== null}
              onClick={() => setChoice(tile.choice)}
              className="flex h-12 w-full min-w-0 items-center gap-3 px-5 text-left text-[0.875rem] -outline-offset-3 transition-colors hover:bg-bg-2 disabled:opacity-60"
            >
              <Check className={clsx("size-4 shrink-0 text-accent", !on && "invisible")} strokeWidth={2.5} aria-hidden />
              <span className={clsx("truncate", on && "font-semibold")}>{tile.title}</span>
              <span className="min-w-0 flex-1 truncate text-[0.8125rem] text-fg-3 tabular">{tile.detail}</span>
              {tile.measured != null && <span className="shrink-0 text-fg-3 tabular">{ms(tile.measured)}</span>}
            </button>
          );
          return tile.hint ? (
            <Tooltip key={tile.id} text={tile.hint} className="!flex min-w-0">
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
          className={clsx(inputClass, "mt-3 !h-10 w-full px-4")}
        />
      )}

      {state?.encryption === "on" && (
        <p className="mt-3 flex items-center gap-2 text-[0.75rem] text-fg-2">
          <Lock className="size-3.5 shrink-0 text-accent" aria-hidden />
          <span className="min-w-0 flex-1">{t("Encrypted over HTTPS")}</span>
          {canDecrypt(state) && (
            <Button size="sm" busy={busy === "decrypt"} disabled={busy !== null} onClick={() => void act("decrypt")}>
              {t("Turn off")}
            </Button>
          )}
        </p>
      )}
      {state?.encryption === "off" && (
        <p className="mt-3 flex items-center gap-2 text-[0.75rem] text-warn">
          <LockOpen className="size-3.5 shrink-0" aria-hidden />
          <span className="min-w-0 flex-1">{t("Not encrypted, so your network can read and change the answers.")}</span>
          <Button size="sm" busy={busy === "encrypt"} disabled={busy !== null} onClick={() => void act("encrypt")}>
            {t("Turn on encryption")}
          </Button>
        </p>
      )}
      {state?.encryption === "unavailable" && (
        <p className="mt-3 flex gap-2 text-[0.75rem] text-warn">
          <LockOpen className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("Not encrypted, so your network can read and change the answers. Turning that on needs Windows 11 and no policy against it.")}
        </p>
      )}
      {instead && (
        <p className="mt-3 flex gap-2 text-[0.75rem] text-fg-3">
          <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("Encrypted DNS is on through {provider} and answers instead of these servers. Turn it off below to use them.", {
            provider: instead,
          })}
        </p>
      )}

      {state?.network && state.network.length > 0 && (
        <p role="status" className="selectable mt-3 flex gap-2 text-[0.75rem] text-warn">
          <TriangleAlert className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          <span>
            {t(
              "Windows keeps IPv4 and IPv6 servers apart, so it also asks {servers} from your network. To replace that too, choose a service above, or enter both IPv4 and IPv6 addresses.",
              { servers: state.network.join(", ") },
            )}
          </span>
        </p>
      )}

      {warpOn && (
        <p className="mt-3 flex gap-2 text-[0.75rem] text-fg-3">
          <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("WARP is on and answers DNS itself, so these servers take effect once WARP is off.")}
        </p>
      )}

      {failure && (
        <Failure message={failure} className="mt-3 flex flex-wrap items-center gap-2">
          {unread && (
            <Button size="sm" onClick={read}>
              {t("Try again")}
            </Button>
          )}
        </Failure>
      )}

      <div className="mt-4 flex min-h-8 items-center gap-2 empty:hidden">
        {choice && (
          <Button variant="primary" disabled={!changed || busy !== null} busy={busy === "apply"} onClick={apply}>
            {wanted && wanted.length === 0 ? t("Use automatic") : t("Use these servers")}
          </Button>
        )}
        {choice && (
          <Button variant="ghost" onClick={() => setChoice(null)} disabled={busy !== null}>
            {t("Cancel")}
          </Button>
        )}
        {(changed || flushed) && (
          <span className="min-w-0 flex-1 text-[0.75rem] text-fg-3">
            {changed ? (
              t("The system may ask for your permission or password.")
            ) : flushed === "done" ? (
              <span className="text-ok" role="status">{t("DNS cache cleared")}</span>
            ) : flushed ? (
              <>
                {t("Names this computer already looked up stay cached.")}{" "}
                <button
                  type="button"
                  className="rounded-sm text-fg-2 underline decoration-fg-3 underline-offset-2 hover:text-fg disabled:opacity-60"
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
        )}
        {state?.saved && (
          <Button onClick={() => void act("restore")} busy={busy === "restore"} disabled={busy !== null}>
            {busy !== "restore" && <RotateCcw className="size-3.5" aria-hidden />}
            {t("Restore {servers}", { servers: describeServers(state.saved.servers) })}
          </Button>
        )}
      </div>
      <EncryptDnsDialog open={asking} onAnswer={(encrypt) => void act("apply", encrypt)} onCancel={() => setAsking(false)} />
      {warning && (
        <div className="mt-3">
          <Notice messages={warning.split("\n")} />
        </div>
      )}
      {state?.saved && (
        <p className="mt-2 text-[0.75rem] text-fg-3">
          {t(
            "Netwend changed the DNS servers of {service}. Restore puts back what was there before, even after a restart.",
            { service: state.saved.service },
          )}
        </p>
      )}
    </section>
  );
}
