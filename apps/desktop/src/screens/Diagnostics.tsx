import clsx from "clsx";
import { Check, ChevronRight, Eraser, FolderX, Gauge, RotateCw, Search } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { errorMessage } from "../api";
import { Button, CopyButton, Mono, PageHeader, SectionLabel, StatusDot } from "../components/ui";
import { modeNames } from "../describe";
import type { Backend, ConnectionCheck, DnsReport, LatencyReport, NetworkCache, Snapshot, StoredFolder } from "../types";
import { palette } from "../palette";
import { t } from "../i18n";

const ms = (value: number) => `${value.toFixed(1)} ms`;

interface Props {
  snapshot: Snapshot;
  backend: Backend;
  check: ConnectionCheck | null;
  checking: boolean;
  /** Discord is installed, or has a profile: Its check is shown only then. */
  withDiscord: boolean;
  onCheck(): void;
  onSnapshot(snapshot: Snapshot): void;
}

export function Diagnostics({ snapshot, backend, check, checking, withDiscord, onCheck, onSnapshot }: Props) {
  const { engine } = snapshot;
  return (
    <div className="flex flex-col gap-7 px-6 pt-5 pb-8">
      <PageHeader title={t("Diagnostics")} description={t("Look at each connection up close, and test a host by hand.")} />

      <section>
        <SectionLabel
          aside={
            <Button size="sm" variant="ghost" onClick={onCheck} disabled={checking}>
              <RotateCw className={clsx("size-3", checking && "animate-spin")} aria-hidden />
              {checking ? t("Checking") : t("Run check")}
            </Button>
          }
        >
          {t("Connection check")}
        </SectionLabel>
        <Rows>
          {check ? (
            <>
              {check.targets.filter((target) => withDiscord || target.name !== "Discord").map((target) => (
                <Expandable
                  key={target.name}
                  state={target.ok ? "ok" : "bad"}
                  title={target.name}
                  value={target.ok && target.ms !== null ? ms(target.ms) : (target.error ? t(target.error) : t("No answer"))}
                  details={[
                    ["Host", target.host],
                    ["Sent", check.path === "proxy" ? t("Through the running proxy") : t("Directly")],
                    ["Result", target.ok ? t("HTTPS answered") : (target.error ? t(target.error) : t("No answer"))],
                    ["Time", target.ms !== null ? ms(target.ms) : "—"],
                    ["Checked", new Date(check.checkedAt).toLocaleTimeString()],
                  ]}
                />
              ))}
              {check.warp && (
                <Expandable
                  state={check.warp.connected ? "ok" : "off"}
                  title="Cloudflare WARP"
                  value={t(check.warp.status)}
                  details={[
                    ["Status", t(check.warp.status)],
                    ["Mode", check.warp.mode ?? "—"],
                    ["Turned on by", check.warp.turnedOnByNetwend ? t("Netwend; Stop puts the old settings back") : t("You, or WARP itself")],
                  ]}
                />
              )}
            </>
          ) : (
            <Skeleton />
          )}
        </Rows>
      </section>

      <section>
        <SectionLabel>{t("Test a host")}</SectionLabel>
        <Rows>
          <Tool
            icon={Gauge}
            title={t("Connection time")}
            hint={t("Opens a TCP connection to port 443 five times and times each. This is setup time, not ping.")}
            action={t("Test")}
            run={(host) => backend.testLatency(host)}
            render={(report) => <LatencyResult report={report} />}
          />
          <Tool
            icon={Search}
            title={t("DNS lookup")}
            hint={t("Asks this computer's resolver. A cached answer comes back fast; it shows that the name resolves.")}
            action={t("Look up")}
            run={(host) => backend.lookupDns(host)}
            render={(report) => <DnsResult report={report} />}
          />
        </Rows>
      </section>

      <ClearCaches backend={backend} />

      <section>
        <SectionLabel>{t("This installation")}</SectionLabel>
        <Rows>
          <Fact term="Version" value={snapshot.version} />
          <Fact
            term="Engine"
            value={
              engine.state === "running"
                ? t("Running {profile} ({mode})", { profile: engine.profile, mode: t(modeNames[engine.mode]) })
                : t("Stopped")
            }
          />
          {engine.state === "running" && engine.proxy && <Fact term="Listening on" value={engine.proxy} mono copy />}
          <Fact term="Adapter" value={snapshot.adapter} mono />
          <Fact
            term="Config file"
            value={snapshot.configPath}
            mono
            copy
            note={snapshot.configExists ? undefined : t("Not created yet; defaults are in use.")}
          />
          <Fact term="State file" value={snapshot.statePath} mono copy />
        </Rows>
      </section>

      <RemoveData backend={backend} onSnapshot={onSnapshot} />
    </div>
  );
}

function Rows({ children }: { children: ReactNode }) {
  return (
    <div className="overflow-hidden rounded-lg bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] [&>*+*]:border-t [&>*+*]:border-line">
      {children}
    </div>
  );
}

const stateColor = { ok: palette.ok, bad: palette.bad, off: palette.fg3 };

function Expandable({
  state,
  title,
  value,
  details,
}: {
  state: keyof typeof stateColor;
  title: string;
  value: string;
  details: [string, string][];
}) {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <button
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex h-10 w-full items-center gap-3 px-3 text-left transition-colors hover:bg-bg-2"
      >
        <ChevronRight
          className={clsx("size-3.5 shrink-0 text-fg-3 transition-transform duration-200", open && "rotate-90")}
          aria-hidden
        />
        <StatusDot color={stateColor[state]} size={6} />
        <span className="flex-1 text-[13px]">{title}</span>
        <span className={clsx("truncate font-mono text-[12px] tabular", state === "bad" ? "text-bad" : "text-fg-2")}>{value}</span>
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.dl
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="overflow-hidden bg-bg-0/60"
          >
            <div className="py-2 pr-3 pl-[52px]">
              {details.map(([term, detail]) => (
                <div key={term} className="flex h-7 items-center gap-4">
                  <dt className="w-24 shrink-0 text-[12px] text-fg-3">{t(term)}</dt>
                  <dd className="min-w-0 flex-1 truncate">
                    <Mono>{detail}</Mono>
                  </dd>
                  {term === "Host" && <CopyButton value={detail} label={t("Copy host")} />}
                </div>
              ))}
            </div>
          </motion.dl>
        )}
      </AnimatePresence>
    </div>
  );
}

function Skeleton() {
  return (
    <>
      {[0, 1].map((row) => (
        <div key={row} className="flex h-10 items-center gap-3 px-3">
          <span className="size-3.5" />
          <span className="h-2 w-24 animate-pulse rounded bg-bg-3" />
          <span className="ml-auto h-2 w-14 animate-pulse rounded bg-bg-3" />
        </div>
      ))}
    </>
  );
}

function Fact({ term, value, mono, copy, note }: { term: string; value: string; mono?: boolean; copy?: boolean; note?: string }) {
  return (
    <div className="flex min-h-10 items-center gap-4 px-3 py-1.5">
      <span className="w-28 shrink-0 text-[12.5px] text-fg-3">{t(term)}</span>
      <span className="min-w-0 flex-1">
        {mono ? <Mono className="block truncate">{value}</Mono> : <span className="selectable text-[13px]">{value}</span>}
        {note && <span className="block text-[11.5px] text-fg-3">{note}</span>}
      </span>
      {copy && <CopyButton value={value} label={t("Copy {term}", { term: t(term) })} />}
    </div>
  );
}

function Tool<Report>({
  icon: Icon,
  title,
  hint,
  action,
  run,
  render,
}: {
  icon: typeof Gauge;
  title: string;
  hint: string;
  action: string;
  run(host: string): Promise<Report>;
  render(report: Report): ReactNode;
}) {
  const [host, setHost] = useState("tedem.dev");
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<Report | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setFailure(null);
    try {
      setReport(await run(host.trim()));
    } catch (error) {
      setReport(null);
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="px-3 py-3">
      <form className="flex items-center gap-3" onSubmit={submit}>
        <Icon className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} aria-hidden />
        <span className="w-32 shrink-0">
          <span className="block text-[13px]">{title}</span>
        </span>
        <input
          value={host}
          onChange={(event) => setHost(event.target.value)}
          aria-label={t("{title}: host", { title })}
          spellCheck={false}
          className="h-8 min-w-0 flex-1 rounded-md bg-bg-0 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
        />
        <Button busy={busy} disabled={host.trim() === ""} className="w-20">
          {busy ? "" : action}
        </Button>
      </form>
      <p className="mt-1.5 pl-7 text-[11.5px] text-fg-3">{hint}</p>
      <div aria-live="polite" className="pl-7 empty:hidden">
        {failure && <p className="mt-3 font-mono text-[12px] text-bad">{failure}</p>}
        {report && <div className="mt-3">{render(report)}</div>}
      </div>
    </div>
  );
}

function LatencyResult({ report }: { report: LatencyReport }) {
  if (!report.address) {
    return (
      <p className="font-mono text-[12px] text-bad">
        {t("Couldn't find {host}: {error}", { host: report.host, error: report.error ?? "" })}
      </p>
    );
  }
  if (!report.stats) {
    return (
      <p className="font-mono text-[12px] text-bad">
        {t("None of {sent} connections to {host} opened: {error}", {
          sent: report.sent,
          host: report.host,
          error: report.error ?? "",
        })}
      </p>
    );
  }
  const { stats } = report;
  const slowest = Math.max(...report.samplesMs.map((sample) => sample ?? 0), 1);
  return (
    <div className="flex items-end gap-6">
      <div>
        <p className="font-mono text-[22px] leading-none tracking-[-0.02em] tabular">{ms(stats.avgMs)}</p>
        <p className="mt-1.5 text-[11.5px] text-fg-3">
          {t("average, {connected} of {sent} opened to", { connected: report.connected, sent: report.sent })}{" "}
          <Mono className="text-[11.5px]">{report.address}</Mono>
        </p>
      </div>
      <ol className="flex h-10 items-end gap-1" aria-label={t("Each attempt, in order")}>
        {report.samplesMs.map((sample, index) => (
          <li key={index} className="flex h-full w-3 items-end" title={sample === null ? t("Failed") : ms(sample)}>
            <motion.span
              className={clsx("block w-full rounded-[2px]", sample === null ? "bg-bad" : "bg-accent/80")}
              initial={{ height: 0 }}
              animate={{ height: `${sample === null ? 100 : Math.max(8, (sample / slowest) * 100)}%` }}
              transition={{ delay: index * 0.04, type: "spring", stiffness: 300, damping: 26 }}
            />
            <span className="sr-only">{sample === null ? t("Failed") : ms(sample)}</span>
          </li>
        ))}
      </ol>
      <dl className="grid grid-cols-3 gap-x-4 text-[11.5px]">
        {(
          [
            ["Fastest", stats.minMs],
            ["Slowest", stats.maxMs],
            ["Jitter", stats.jitterMs],
          ] as const
        ).map(([term, value]) => (
          <div key={term}>
            <dt className="text-fg-3">{t(term)}</dt>
            <dd className="font-mono text-fg-2 tabular">{ms(value)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function DnsResult({ report }: { report: DnsReport }) {
  if (report.error) {
    return (
      <p className="font-mono text-[12px] text-bad">
        {t("Couldn't find {host}: {error}", { host: report.host, error: report.error })}
      </p>
    );
  }
  return (
    <div>
      <p className="text-[11.5px] text-fg-3">
        {report.addresses.length === 1
          ? t("{count} address in", { count: report.addresses.length })
          : t("{count} addresses in", { count: report.addresses.length })}{" "}
        <span className="font-mono tabular">{ms(report.elapsedMs)}</span>
      </p>
      <ul className="mt-1.5 flex flex-col">
        {report.addresses.map((address) => (
          <li key={address} className="flex h-7 items-center gap-2">
            <Mono className="text-fg">{address}</Mono>
            <CopyButton value={address} label={t("Copy address")} />
          </li>
        ))}
      </ul>
    </div>
  );
}

function size(bytes: number): string {
  if (bytes < 1024) return t("{count} bytes", { count: bytes });
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

type Removal =
  | { step: "idle" }
  | { step: "checking" }
  | { step: "confirm"; folders: StoredFolder[] }
  | { step: "removing"; folders: StoredFolder[] }
  | { step: "empty" }
  | { step: "removed" };

/** Deletes Netwend's files after showing exactly what goes. */
function RemoveData({ backend, onSnapshot }: Pick<Props, "backend" | "onSnapshot">) {
  const [removal, setRemoval] = useState<Removal>({ step: "idle" });
  const [error, setError] = useState<string | null>(null);

  async function review() {
    setError(null);
    setRemoval({ step: "checking" });
    try {
      const folders = await backend.storedData();
      setRemoval(folders.length ? { step: "confirm", folders } : { step: "empty" });
    } catch (caught) {
      setError(errorMessage(caught));
      setRemoval({ step: "idle" });
    }
  }

  async function remove(folders: StoredFolder[]) {
    setError(null);
    setRemoval({ step: "removing", folders });
    try {
      onSnapshot(await backend.removeData());
      setRemoval({ step: "removed" });
    } catch (caught) {
      setError(errorMessage(caught));
      setRemoval({ step: "confirm", folders });
    }
  }

  const listed = removal.step === "confirm" || removal.step === "removing" ? removal.folders : null;

  return (
    <section>
      <SectionLabel>{t("Netwend's files")}</SectionLabel>
      <Rows>
        {listed ? (
          <div className="p-3">
            <p className="text-[13px]">{t("These folders and everything in them will be deleted:")}</p>
            <ul className="mt-2">
              {listed.map((folder) => (
                <li key={folder.path} className="flex h-8 items-center justify-between gap-4">
                  <Mono className="truncate">{folder.path}</Mono>
                  <span className="shrink-0 font-mono text-[12px] text-fg-3 tabular">{size(folder.bytes)}</span>
                </li>
              ))}
            </ul>
            <p className="mt-2 max-w-[64ch] text-[12.5px] text-fg-3">
              {t(
                "Netwend stops and your profiles go back to the defaults. This can't be undone. The app itself stays; to remove it, move it to the Trash.",
              )}
            </p>
            {error && <p className="selectable mt-2 font-mono text-[12px] text-bad">{error}</p>}
            <div className="mt-3 flex gap-2">
              <Button
                variant="danger"
                className="bg-bad/10"
                busy={removal.step === "removing"}
                onClick={() => void remove(listed)}
              >
                {removal.step === "removing" ? t("Deleting") : t("Delete files")}
              </Button>
              <Button
                variant="ghost"
                disabled={removal.step === "removing"}
                onClick={() => {
                  setError(null);
                  setRemoval({ step: "idle" });
                }}
              >
                {t("Cancel")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex min-h-12 flex-wrap items-center justify-between gap-3 px-3 py-2">
            <p className="max-w-[56ch] text-[12.5px] text-fg-2">
              {removal.step === "removed"
                ? t("Netwend's files are deleted. It's running with default settings.")
                : removal.step === "empty"
                  ? t("Netwend has no files on this computer.")
                  : t("Settings, and files left by earlier versions. You'll see the list before anything is deleted.")}
            </p>
            {removal.step !== "removed" && removal.step !== "empty" && (
              <Button size="sm" busy={removal.step === "checking"} onClick={() => void review()}>
                <FolderX className="size-3.5" aria-hidden />
                {t("Remove Netwend's files")}
              </Button>
            )}
            {error && <p className="selectable w-full font-mono text-[12px] text-bad">{error}</p>}
          </div>
        )}
      </Rows>
    </section>
  );
}

const caches: { id: NetworkCache; title: string; hint: string }[] = [
  {
    id: "dns",
    title: "DNS cache",
    hint: "Names already looked up. Clear it after changing DNS servers, or when a site still goes to an old address.",
  },
  {
    id: "neighbors",
    title: "Local network cache",
    hint: "Addresses of devices on your network, such as the router (ARP). Clear it after changing routers or networks. Connections may pause for a moment.",
  },
];

/** Clears the operating system's network caches. Nothing needs undoing: They fill again on their own. */
export function ClearCaches({ backend }: { backend: Backend }) {
  const [chosen, setChosen] = useState<NetworkCache[]>(["dns"]);
  const [busy, setBusy] = useState(false);
  const [cleared, setCleared] = useState<{ caches: NetworkCache[]; at: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  const toggle = (id: NetworkCache) =>
    setChosen((list) => (list.includes(id) ? list.filter((item) => item !== id) : [...list, id]));

  async function clear() {
    setConfirming(false);
    setBusy(true);
    setError(null);
    try {
      setCleared({ caches: await backend.flushCaches(chosen), at: Date.now() });
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section>
      <SectionLabel>{t("Network caches")}</SectionLabel>
      <Rows>
        {caches.map((cache) => {
          const on = chosen.includes(cache.id);
          return (
            <label key={cache.id} className="flex cursor-default items-start gap-3 px-3 py-2.5 hover:bg-bg-2/60">
              <input
                type="checkbox"
                checked={on}
                onChange={() => toggle(cache.id)}
                disabled={busy}
                className="peer sr-only"
              />
              <span
                aria-hidden
                className={clsx(
                  "mt-0.5 grid size-4 shrink-0 place-items-center rounded-[4px] transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-accent/60",
                  on ? "bg-accent text-bg-0" : "shadow-[inset_0_0_0_1px_var(--color-line-2)]",
                )}
              >
                {on && <Check className="size-3" strokeWidth={3} />}
              </span>
              <span className="min-w-0">
                <span className="block text-[13px]">{t(cache.title)}</span>
                <span className="block max-w-[70ch] text-[12px] text-fg-3">{t(cache.hint)}</span>
              </span>
              {cleared?.caches.includes(cache.id) && (
                <span className="ml-auto shrink-0 self-center text-[12px] text-ok">
                  {t("Cleared {time}", {
                    time: new Date(cleared.at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
                  })}
                </span>
              )}
            </label>
          );
        })}
        <div className="flex min-h-12 flex-wrap items-center justify-between gap-3 px-3 py-2">
          <p className="text-[12px] text-fg-3">
            {t("Caches fill again on their own, so there's nothing to undo. macOS asks for your password.")}
          </p>
          <Button size="sm" busy={busy} disabled={chosen.length === 0} onClick={() => setConfirming(true)}>
            {!busy && <Eraser className="size-3.5" aria-hidden />}
            {busy ? t("Clearing") : t("Clear caches")}
          </Button>
          {error && <p className="selectable w-full font-mono text-[12px] text-bad">{error}</p>}
        </div>
      </Rows>
      <ConfirmClear open={confirming} caches={chosen} onConfirm={() => void clear()} onCancel={() => setConfirming(false)} />
    </section>
  );
}

const isMac = navigator.userAgent.includes("Mac");

/** What clearing each cache does, in full, for the warning before it runs. */
function effects(cache: NetworkCache): { title: string; does: string; after: string[] } {
  if (cache === "dns")
    return {
      title: t("DNS cache"),
      does: isMac
        ? t("Netwend runs dscacheutil -flushcache and restarts mDNSResponder, the part of macOS that looks up names. Every name this computer has looked up is forgotten.")
        : t("Netwend runs ipconfig /flushdns. Every name this computer has looked up is forgotten."),
      after: [
        t("The next visit to each site asks the DNS server again, so the first page or app connection can take a few milliseconds to a second longer."),
        t("Sites that moved to a new address are found at the new one."),
        t("Connections already open, such as a call or a download, carry on."),
      ],
    };
  return {
    title: t("Local network cache"),
    does: isMac
      ? t("Netwend runs arp -a -d, which deletes every entry in the table that links addresses on your network to devices, the router included.")
      : t("Netwend runs netsh interface ip delete arpcache, which deletes every entry in the table that links addresses on your network to devices, the router included."),
    after: [
      t("This computer asks again which device has each address; for a moment, usually under a second, traffic may pause."),
      t("A game, call, or stream may stutter briefly; downloads carry on."),
      t("Useful after changing routers or networks, or when a device on your network can't be reached."),
    ],
  };
}

/** Says, before anything runs, exactly what clearing the chosen caches does and what follows. */
function ConfirmClear({
  open,
  caches,
  onConfirm,
  onCancel,
}: {
  open: boolean;
  caches: NetworkCache[];
  onConfirm(): void;
  onCancel(): void;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  // On the page itself: The screen around it is animated, which would pin a fixed layer to the screen, not the window.
  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-50 flex overflow-y-auto bg-black/45 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onClick={onCancel}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="clear-title"
            aria-describedby="clear-text"
            tabIndex={-1}
            // Focus the dialog without scrolling, so a tall one opens at its top.
            ref={(node) => node?.focus({ preventScroll: true })}
            className="m-auto w-full max-w-[460px] rounded-xl bg-bg-2 p-5 outline-none shadow-[inset_0_0_0_1px_var(--color-line-2),0_24px_60px_rgb(0_0_0/0.45)]"
            initial={{ opacity: 0, y: 8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.98 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="clear-title" className="text-[15px] font-medium tracking-[-0.01em]">
              {caches.length > 1 ? t("Clear these network caches?") : t("Clear this network cache?")}
            </h2>
            <p id="clear-text" className="mt-1.5 text-[12.5px] leading-relaxed text-fg-2">
              {isMac
                ? t("This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. macOS asks for your administrator password first.")
                : t("This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. Windows may ask to allow the change first.")}
            </p>

            <div className="mt-4 space-y-3">
              {caches.map((cache) => {
                const effect = effects(cache);
                return (
                  <div key={cache} className="rounded-lg bg-bg-1 p-3 shadow-[inset_0_0_0_1px_var(--color-line)]">
                    <h3 className="text-[13px] font-medium">{effect.title}</h3>
                    <p className="mt-1 text-[12px] leading-relaxed text-fg-2">{effect.does}</p>
                    <p className="mt-2 text-[11.5px] font-medium text-fg-3">{t("What happens next")}</p>
                    <ul className="mt-1 space-y-1">
                      {effect.after.map((line) => (
                        <li key={line} className="flex gap-2 text-[12px] leading-relaxed text-fg-2">
                          <span aria-hidden className="mt-[7px] size-1 shrink-0 rounded-full bg-fg-3" />
                          {line}
                        </li>
                      ))}
                    </ul>
                  </div>
                );
              })}
            </div>

            <p className="mt-3 text-[12px] leading-relaxed text-fg-3">
              {t("Nothing is deleted from your files, browsers, or apps, and no setting needs putting back.")}
            </p>

            <div className="mt-5 flex justify-end gap-2">
              <Button variant="ghost" onClick={onCancel}>
                {t("Cancel")}
              </Button>
              <Button variant="primary" onClick={onConfirm}>
                <Eraser className="size-3.5" aria-hidden />
                {t("Clear caches")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
