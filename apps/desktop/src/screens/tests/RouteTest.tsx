import clsx from "clsx";
import { CircleCheck, CircleDashed, Laptop } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { Button, CopyButton, CopyReport, Mono } from "../../components/ui";
import { ms, num } from "../../format";
import { fromBackend, t } from "../../i18n";
import { EASE } from "../../motion";
import { cancelRun, startTrace, useRuns, wasCanceled } from "../../runs";
import { average, delayStarts, routeLine, traceText, verdict } from "../../trace";
import type { Backend, Hop, TraceReport } from "../../types";
import { RunButton, TestRow } from "./TestRow";

/** The routers on the way to the host, and the delay each one adds. */
export function RouteTest({ backend, host, route }: { backend: Backend; host: string; route: string }) {
  const { active, canceling, trace } = useRuns();
  const tracing = active === "route";
  const hops = trace?.hops ?? [];
  const report = trace?.report ?? null;
  const failure = trace?.failure ?? null;
  // How traffic left when the trace ran, which may not be how it leaves now.
  const tracedRoute = trace?.route ?? route;

  const slowest = Math.max(1, ...hops.map((hop) => average(hop) ?? 0));
  const marks = delayStarts(hops);

  return (
    <TestRow
      title={t("Route")}
      hint={
        active === "load"
          ? t("The load test is running. A trace can start when it ends.")
          : active === "checkup"
          ? t("A checkup is running. A trace can start when it ends.")
          : t(
              "The routers on the way, and the delay each one adds. Routers often answer slowly or not at all while passing traffic quickly, so only delay that carries on to the end means something. It takes up to a minute.",
            )
      }
      ran={trace?.host}
      action={
        tracing ? (
          <Button busy={canceling} onClick={() => void cancelRun(backend)} className="min-w-24 shrink-0">
            {t("Cancel")}
          </Button>
        ) : (
          <RunButton busy={false} disabled={!host || active !== null} label={t("Trace")} onClick={() => void startTrace(backend, host, route)} />
        )
      }
    >
      {failure && (
        <p role="alert" className="selectable mt-4 tabular text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}

      {trace && !failure && (
        <section aria-label={t("Route to {host}", { host: trace.host })} className="mt-3">
          <ol className="relative">
            <Endpoint icon={Laptop} label={t("This computer")} detail={routeLine(tracedRoute)} />
            <AnimatePresence initial={false}>
              {hops.map((hop) => (
                <HopRow key={hop.ttl} hop={hop} slowest={slowest} delayStarts={marks.has(hop.ttl)} target={report?.address ?? null} />
              ))}
            </AnimatePresence>
            {tracing && (
              <li className="relative flex h-9 items-center gap-3 pl-1">
                <span className="w-6 text-right text-[0.6875rem] text-fg-3 tabular">{hops.length + 1}</span>
                <Rail />
                <span className="h-2 w-28 rounded bg-bg-3" />
                <span className="sr-only" role="status">
                  {t("Tracing")}
                </span>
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
          {report && <Verdict report={report} route={tracedRoute} delayFound={marks.size > 0} />}
          {report && (hops.length > 0 || !wasCanceled(report)) && (
            <div className="mt-2 flex justify-end">
              <CopyReport text={() => traceText(trace.host, tracedRoute, hops, report, trace.at)} />
            </div>
          )}
        </section>
      )}

    </TestRow>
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
        <span className="relative mt-auto mb-auto grid size-5 place-items-center rounded-full bg-bg-1">
          <Icon className={clsx("size-4", tone === "ok" ? "text-ok" : tone === "muted" ? "text-fg-3" : "text-fg-2")} strokeWidth={1.75} />
        </span>
      </span>
      <span className="selectable text-[0.8125rem]">{label}</span>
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
      transition={{ duration: 0.2, ease: EASE }}
      className="group relative flex h-9 items-center gap-3 rounded-md pl-1 hover:bg-bg-2"
    >
      <span className="w-6 text-right text-[0.6875rem] text-fg-3 tabular">{hop.ttl}</span>
      <span className="relative flex w-3 shrink-0 justify-center self-stretch" aria-hidden>
        <span className="absolute inset-y-0 w-px bg-line-2" />
        <span
          className={clsx(
            "relative my-auto size-[7px] rounded-full",
            silent ? "bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-fg-3)]" : delayStarts ? "bg-warn" : isTarget ? "bg-ok" : "bg-fg-2",
          )}
        />
      </span>
      <span className="flex w-44 shrink-0 items-center gap-1">
        {silent ? (
          <span className="text-[0.8125rem] text-fg-3">{t("No answer")}</span>
        ) : (
          <>
            <Mono className="truncate text-fg">{hop.address}</Mono>
            <CopyButton value={hop.address!} label={t("Copy address")} />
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
      <span className="selectable flex w-40 shrink-0 justify-end gap-2 text-[0.75rem] text-fg-3 tabular">
        {hop.samplesMs.map((sample, index) => (
          <span key={index} className={clsx("w-11 text-right", sample === null && "opacity-60")}>
            {sample === null ? "*" : num(sample, 1)}
          </span>
        ))}
      </span>
      <span className={clsx("selectable w-16 shrink-0 pr-2 text-right  text-[0.75rem] tabular", delayStarts ? "text-warn" : "text-fg")}>
        {avg === null ? "—" : ms(avg)}
      </span>
      {delayStarts && <span className="sr-only">{t("Delay starts here")}</span>}
    </motion.li>
  );
}

function Verdict({ report, route, delayFound }: { report: TraceReport; route: string; delayFound: boolean }) {
  const { text, tone } = verdict(report, route, delayFound);
  return (
    <p
      role="status"
      className={clsx(
        "selectable mt-4 rounded-lg px-3 py-2.5 text-[0.8125rem]",
        tone === "ok" ? "bg-ok/8 text-ok" : tone === "warn" ? "bg-warn/8 text-warn" : "bg-bg-2 text-fg-2",
      )}
    >
      {text}
    </p>
  );
}
