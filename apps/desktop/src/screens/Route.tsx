import clsx from "clsx";
import { CircleCheck, CircleDashed, Laptop, Route as RouteIcon } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState, type FormEvent } from "react";
import { errorMessage } from "../api";
import { Button, CopyButton, Mono, PageHeader } from "../components/ui";
import { t } from "../i18n";
import type { Backend, Hop, TraceReport } from "../types";

const suggestions = ["tedem.dev", "gateway.discord.gg", "1.1.1.1", "www.google.com"];

const average = (hop: Hop): number | null => {
  const answered = hop.samplesMs.filter((ms): ms is number => ms !== null);
  return answered.length ? answered.reduce((sum, ms) => sum + ms, 0) / answered.length : null;
};

/**
 * Where delay is added along the way. A hop counts only when the hops after it
 * stay slow too; a router that answers probes slowly but forwards quickly
 * shows a jump that the next hop takes back.
 */
function delayStarts(hops: Hop[]): Set<number> {
  const marks = new Set<number>();
  const answered = hops.map((hop) => ({ ttl: hop.ttl, avg: average(hop) })).filter((hop) => hop.avg !== null) as {
    ttl: number;
    avg: number;
  }[];
  for (let index = 1; index < answered.length; index++) {
    const before = answered[index - 1].avg;
    const jump = answered[index].avg - before;
    if (jump < 25) continue;
    const later = answered.slice(index + 1);
    if (later.every((hop) => hop.avg > before + jump * 0.6)) marks.add(answered[index].ttl);
  }
  return marks;
}

export function Route({ backend, route }: { backend: Backend; route: string }) {
  const [host, setHost] = useState("tedem.dev");
  const [hops, setHops] = useState<Hop[]>([]);
  const [report, setReport] = useState<TraceReport | null>(null);
  const [tracing, setTracing] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function run(target: string) {
    const clean = target.trim();
    if (!clean || tracing) return;
    setHost(clean);
    setTracing(clean);
    setHops([]);
    setReport(null);
    setFailure(null);
    try {
      const done = await backend.traceRoute(clean, (hop) => setHops((current) => [...current, hop]));
      setReport(done);
      setHops(done.hops);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setTracing(null);
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(host);
  };

  const slowest = Math.max(1, ...hops.map((hop) => average(hop) ?? 0));
  const marks = delayStarts(hops);
  const shownHost = tracing ?? report?.host ?? host;

  return (
    <div className="flex min-h-full flex-col px-6 pt-5 pb-6">
      <PageHeader title={t("Route")} description={t("The routers between this computer and a host, and the delay each one adds.")} />

      <form onSubmit={submit} className="flex items-center gap-2">
        <input
          value={host}
          onChange={(event) => setHost(event.target.value)}
          aria-label={t("Host to trace")}
          spellCheck={false}
          className="h-8 min-w-0 flex-1 rounded-md bg-bg-1 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
        />
        <Button variant="primary" busy={tracing !== null} disabled={!host.trim()} className="w-24">
          {tracing ? t("Tracing") : t("Trace")}
        </Button>
      </form>
      <div className="mt-2 flex flex-wrap gap-1.5">
        {suggestions.map((suggestion) => (
          <button
            key={suggestion}
            type="button"
            disabled={tracing !== null}
            onClick={() => void run(suggestion)}
            className="rounded-md bg-bg-1 px-2 py-0.5 font-mono text-[11.5px] text-fg-3 shadow-[inset_0_0_0_1px_var(--color-line)] transition-colors hover:text-fg disabled:opacity-50"
          >
            {suggestion}
          </button>
        ))}
      </div>

      {failure && <p className="selectable mt-4 font-mono text-[12px] text-bad">{failure}</p>}

      {(hops.length > 0 || tracing || report) && (
        <section aria-label={t("Route to {host}", { host: shownHost })} aria-live="polite" className="mt-5">
          <ol className="relative">
            <Endpoint icon={Laptop} label={t("This computer")} detail={route === "Direct" ? t("Direct connection") : t("Through {route}", { route: t(route) })} />
            <AnimatePresence initial={false}>
              {hops.map((hop) => (
                <HopRow key={hop.ttl} hop={hop} slowest={slowest} delayStarts={marks.has(hop.ttl)} target={report?.address ?? null} />
              ))}
            </AnimatePresence>
            {tracing && (
              <li className="relative flex h-9 items-center gap-3 pl-1">
                <span className="w-6 text-right font-mono text-[11px] text-fg-3 tabular">{hops.length + 1}</span>
                <Rail />
                <span className="h-2 w-28 animate-pulse rounded bg-bg-3" />
              </li>
            )}
            {report && !report.error && (
              <Endpoint
                icon={report.reached ? CircleCheck : CircleDashed}
                label={report.host}
                detail={report.address ?? undefined}
                tone={report.reached ? "ok" : "muted"}
                last
              />
            )}
          </ol>
          {report && <Verdict report={report} route={route} delayFound={marks.size > 0} />}
        </section>
      )}

      {!hops.length && !tracing && !report && !failure && (
        <div className="m-auto flex flex-col items-center gap-3 py-10 text-center">
          <RouteIcon className="size-6 text-fg-3" strokeWidth={1.5} aria-hidden />
          <p className="max-w-[44ch] text-[13px] text-fg-3">
            {t("Trace a host to see each router on the way and where delay builds up. It takes up to a minute.")}
          </p>
        </div>
      )}

      <p className="mt-auto pt-6 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Uses the system's traceroute with ICMP echo probes: three per hop, one second each, stopping after six silent hops in a row. Routers often answer probes slowly or not at all while passing traffic quickly, so only delay that carries on to the end means something.",
        )}
      </p>
    </div>
  );
}

function Rail({ last = false }: { last?: boolean }) {
  return (
    <span className="relative flex w-3 shrink-0 justify-center self-stretch" aria-hidden>
      <span className={clsx("absolute top-0 w-px bg-line-2", last ? "h-1/2" : "bottom-0")} />
    </span>
  );
}

function Endpoint({
  icon: Icon,
  label,
  detail,
  tone,
  last = false,
}: {
  icon: typeof Laptop;
  label: string;
  detail?: string;
  tone?: "ok" | "muted";
  last?: boolean;
}) {
  return (
    <li className="relative flex h-10 items-center gap-3 pl-1">
      <span className="w-6" />
      <span className="relative flex w-3 shrink-0 justify-center self-stretch" aria-hidden>
        <span className={clsx("absolute w-px bg-line-2", last ? "top-0 h-1/2" : "top-1/2 bottom-0")} />
        <span className="relative mt-auto mb-auto grid size-5 place-items-center rounded-full bg-bg-0">
          <Icon className={clsx("size-4", tone === "ok" ? "text-ok" : tone === "muted" ? "text-fg-3" : "text-fg-2")} strokeWidth={1.75} />
        </span>
      </span>
      <span className="text-[13px]">{label}</span>
      {detail && <Mono className="text-fg-3">{detail}</Mono>}
    </li>
  );
}

function HopRow({ hop, slowest, delayStarts, target }: { hop: Hop; slowest: number; delayStarts: boolean; target: string | null }) {
  const avg = average(hop);
  const silent = hop.address === null;
  const isTarget = hop.address !== null && hop.address === target;
  return (
    <motion.li
      initial={{ opacity: 0, y: -4 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
      className="group relative flex h-9 items-center gap-3 rounded-md pl-1 hover:bg-bg-1"
    >
      <span className="w-6 text-right font-mono text-[11px] text-fg-3 tabular">{hop.ttl}</span>
      <span className="relative flex w-3 shrink-0 justify-center self-stretch" aria-hidden>
        <span className="absolute inset-y-0 w-px bg-line-2" />
        <span
          className={clsx(
            "relative my-auto size-[7px] rounded-full",
            silent ? "bg-bg-0 shadow-[inset_0_0_0_1px_var(--color-fg-3)]" : delayStarts ? "bg-warn" : isTarget ? "bg-ok" : "bg-fg-2",
          )}
        />
      </span>
      <span className="flex w-44 shrink-0 items-center gap-1">
        {silent ? (
          <span className="text-[12.5px] text-fg-3">{t("No answer")}</span>
        ) : (
          <>
            <Mono className="truncate text-fg">{hop.address}</Mono>
            <span className="opacity-0 transition-opacity group-hover:opacity-100">
              <CopyButton value={hop.address!} label={t("Copy address")} />
            </span>
          </>
        )}
      </span>
      <span className="relative h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-bg-2">
        {avg !== null && (
          <motion.span
            className={clsx("absolute inset-y-0 left-0 rounded-full", delayStarts ? "bg-warn/80" : "bg-fg-3/60")}
            initial={{ width: 0 }}
            animate={{ width: `${Math.max(2, (avg / slowest) * 100)}%` }}
            transition={{ type: "spring", stiffness: 220, damping: 30 }}
          />
        )}
      </span>
      <span className="flex w-40 shrink-0 justify-end gap-2 font-mono text-[11.5px] text-fg-3 tabular">
        {hop.samplesMs.map((ms, index) => (
          <span key={index} className={clsx("w-11 text-right", ms === null && "text-fg-3/60")}>
            {ms === null ? "*" : ms.toFixed(1)}
          </span>
        ))}
      </span>
      <span className={clsx("w-16 shrink-0 pr-2 text-right font-mono text-[12px] tabular", delayStarts ? "text-warn" : "text-fg")}>
        {avg === null ? "—" : `${avg.toFixed(0)} ms`}
      </span>
      {delayStarts && <span className="sr-only">{t("Delay starts here")}</span>}
    </motion.li>
  );
}

const hopCount = (count: number) => (count === 1 ? t("1 hop") : t("{count} hops", { count }));

function Verdict({ report, route, delayFound }: { report: TraceReport; route: string; delayFound: boolean }) {
  let text: string;
  let tone: "ok" | "warn" | "muted" = "muted";
  if (report.error) {
    text = report.error;
    tone = "warn";
  } else if (report.gaveUpAfterSilence !== null) {
    text =
      route === "Cloudflare WARP"
        ? t(
            "No router answered for {count} hops in a row, so the trace stopped. WARP carries this computer's traffic in a tunnel, which hides the routers inside it; turn WARP off to see the route your provider takes.",
            { count: report.gaveUpAfterSilence },
          )
        : t(
            "No router answered for {count} hops in a row, so the trace stopped. Many networks drop these probes while passing ordinary traffic.",
            { count: report.gaveUpAfterSilence },
          );
  } else if (report.reached && route === "Cloudflare WARP" && report.hops.length <= 2) {
    tone = "ok";
    text = t(
      "Reached {host} through WARP. The tunnel carries traffic to Cloudflare in one step, so the routers of your provider and Cloudflare's network don't show; turn WARP off to see them.",
      { host: report.host },
    );
  } else if (report.reached) {
    tone = delayFound ? "warn" : "ok";
    text = delayFound
      ? t("Reached {host} in {count}. Delay rises at the marked hop and stays up after it.", { host: report.host, count: hopCount(report.hops.length) })
      : t("Reached {host} in {count} with no lasting jump in delay along the way.", { host: report.host, count: hopCount(report.hops.length) });
  } else {
    text = t("Didn't reach {host} within {count} hops. The host may not answer these probes even though it works.", {
      host: report.host,
      count: report.hops.length,
    });
  }
  return (
    <p
      className={clsx(
        "mt-4 rounded-lg px-3 py-2.5 text-[12.5px]",
        tone === "ok" ? "bg-ok/8 text-ok" : tone === "warn" ? "bg-warn/8 text-warn" : "bg-bg-1 text-fg-2",
      )}
    >
      {text}
    </p>
  );
}
