import clsx from "clsx";
import { Pause, Play, Plus, RotateCcw, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useId, useMemo, useState, type FormEvent, type PointerEvent } from "react";
import { Segmented } from "../components/controls";
import { Disclosure } from "../components/rows";
import { Button, CopyReport, IconButton, Page, Tooltip } from "../components/ui";
import { clock, dateTime, ms, num } from "../format";
import { useKept } from "../kept";
import { cleanHost, monitor, quality, summarize, useMonitor, WINDOW, type Sample, type SeriesStats, type Target } from "../monitor";
import { rich } from "../rich";
import { routeLine, routeWord } from "../trace";
import { palette } from "../palette";
import { t } from "../i18n";
import type { Backend } from "../types";
import { Outages } from "./Outages";

/** Samples on the chart: half a minute at first, then one minute and two as they come in. */
const SPANS = [30, 60, 120];

const fmt = (value: number | null, digits = 0) => (value === null ? null : num(value, digits));
/** One decimal for a small loss, so a single lost sample still shows. */
const lossDigits = (percent: number) => (percent > 0 && percent < 10 ? 1 : 0);

/** The last minute of every host as plain text, for the clipboard. */
function monitorText(targets: Target[], route: string): string {
  const lines = [t("Monitor"), `${dateTime(Date.now())} - ${routeLine(route)}`, t("The last minute, one sample a second."), ""];
  for (const target of targets) {
    const stats = summarize(target.samples.slice(-WINDOW));
    lines.push(
      stats.avg === null || stats.min === null || stats.max === null
        ? t("{host}: no answer in {sent} samples", { host: target.host, sent: stats.sent })
        : t("{host}: average {avg}, min {min}, max {max}, 95th {p95}, jitter {jitter}, loss {loss} ({lost} of {sent})", {
            host: target.host,
            avg: ms(stats.avg),
            min: ms(stats.min),
            max: ms(stats.max),
            p95: stats.p95 === null ? "—" : ms(stats.p95),
            jitter: stats.jitter === null ? "—" : ms(stats.jitter, 1),
            loss: t("{value}%", { value: num(stats.lossPercent, lossDigits(stats.lossPercent)) }),
            lost: stats.lost,
            sent: stats.sent,
          }),
    );
  }
  return lines.join("\n");
}

type View = "now" | "outages";

/** The connection as it is now, and when it was gone. */
export function Monitor({ backend, route, logging, onLog }: { backend: Backend; route: string; /** The outage log is on. */ logging: boolean; /** Turns it on. */ onLog(): void }) {
  const [view, setView] = useKept<View>("monitor.view", "now");
  return (
    <Page title={t("Monitor")}>
      <div className="mb-8 flex shrink-0 justify-center short:mb-5">
        <Segmented<View>
          label={t("What to show")}
          value={view}
          onChange={setView}
          options={[
            { value: "now", label: t("Now") },
            { value: "outages", label: t("Outages") },
          ]}
        />
      </div>
      {view === "now" ? <Live route={route} /> : <Outages backend={backend} logging={logging} onLog={onLog} />}
    </Page>
  );
}

function Live({ route }: { route: string }) {
  const { targets, running } = useMonitor();
  const [chosen, setChosen] = useKept("monitor.chosen", targets[0]?.host ?? "");
  const selected = targets.find((target) => target.host === chosen) ?? targets[0];
  const hasData = targets.some((target) => target.samples.length > 0);

  return (
    <>
      {selected && <Focus host={selected.host} samples={selected.samples} running={running} route={route} />}
      <Hosts targets={targets} selected={selected?.host} onSelect={setChosen} />
      {selected && <More samples={selected.samples} report={() => monitorText(targets, route)} hasData={hasData} />}
    </>
  );
}

function Focus({ host, samples, running, route }: { host: string; samples: Sample[]; running: boolean; route: string }) {
  const stats = useMemo(() => summarize(samples.slice(-WINDOW)), [samples]);
  const last = samples[samples.length - 1];
  return (
    <section aria-label={t("{host} over time", { host })} className="shrink-0">
      <div className="flex items-end justify-between gap-6">
        <div className="min-w-0">
          <div className="flex h-7 items-center gap-1.5">
            <h2 className="truncate text-[0.9375rem] text-fg-3">{host}</h2>
            {(running || samples.length > 0) && (
              <IconButton label={running ? t("Pause") : t("Resume")} onClick={running ? monitor.pause : monitor.start} className="!size-7">
                {running ? <Pause className="size-3.5" aria-hidden /> : <Play className="size-3.5" aria-hidden />}
              </IconButton>
            )}
          </div>
          <p className="text-[3.5rem] leading-[1.1] font-semibold tracking-[-0.01em] whitespace-nowrap tabular" aria-live="off">
            {!last ? (
              <span className="text-[2.75rem]">{t("Not measured yet")}</span>
            ) : last.ms === null ? (
              <span className="text-bad">{t("lost")}</span>
            ) : (
              <span className="text-[1.5rem] font-medium tracking-normal text-fg-3">
                {rich("{value} ms", { value: <span className="text-[3.5rem] font-semibold tracking-[-0.01em] text-fg">{num(last.ms)}</span> })}
              </span>
            )}
          </p>
        </div>
        <dl className={clsx("flex shrink-0 gap-[34px] pb-[7px]", !last && "hidden")}>
          <Stat term={t("Min")} value={fmt(stats.min)} unit="ms" />
          <Stat term={t("Max")} value={fmt(stats.max)} unit="ms" />
          <Stat
            term={t("Loss")}
            value={stats.sent ? fmt(stats.lossPercent, lossDigits(stats.lossPercent)) : null}
            unit="%"
            hint={t("{lost} of {sent} samples in the last minute were lost", { lost: stats.lost, sent: stats.sent })}
            tone={lossTone(stats.lossPercent)}
          />
        </dl>
      </div>
      <Chart samples={samples} running={running} route={route} />
    </section>
  );
}

/** The numbers fewer people need, and what all of them mean; closed until it is asked for. */
function More({ samples, report, hasData }: { samples: Sample[]; report(): string; hasData: boolean }) {
  const stats = useMemo(() => summarize(samples.slice(-WINDOW)), [samples]);
  return (
    <section className="card mt-4 shrink-0 overflow-hidden">
      <Disclosure className="flex" summary={<span className="text-[0.875rem]">{t("Details")}</span>}>
        <div className="px-5 py-4">
          <dl className="flex flex-wrap gap-x-[34px] gap-y-3">
            <Stat term={t("Average")} value={fmt(stats.avg)} unit="ms" />
            <Stat term={t("95th")} value={fmt(stats.p95)} unit="ms" hint={t("95 of 100 samples were this fast or faster")} />
            <Stat
              term={t("Jitter")}
              value={fmt(stats.jitter, 1)}
              unit="ms"
              hint={t("Average change between one sample and the next. Voice and games feel it before they feel latency.")}
              tone={stats.jitter !== null && stats.jitter > 30 ? "bad" : stats.jitter !== null && stats.jitter > 10 ? "warn" : undefined}
            />
          </dl>
          <p className="mt-4 text-[0.75rem] leading-relaxed text-fg-3">
            {t(
              "Each sample opens a TCP connection to port 443: setup time, not ICMP ping. A lost sample is an attempt that failed or took over two seconds. Samples take this computer's own route: through WARP while the WARP app connects the whole computer, directly otherwise. Summary numbers cover the last minute; nothing is stored after you quit.",
            )}
          </p>
          <div className="mt-3 -ml-3 flex gap-1">
            <CopyReport text={report} disabled={!hasData} />
            <Button size="sm" variant="ghost" onClick={monitor.clear} disabled={!hasData}>
              <RotateCcw className="size-3.5" aria-hidden />
              {t("Clear measurements")}
            </Button>
          </div>
        </div>
      </Disclosure>
    </section>
  );
}

const lossTone = (percent: number) => (percent >= 5 ? "bad" : percent > 0 ? "warn" : undefined);

function Stat({ term, value, unit, hint, tone }: { term: string; value: string | null; unit: "ms" | "%"; hint?: string; tone?: "warn" | "bad" }) {
  return (
    <div>
      <dt className="text-[0.8125rem] text-fg-3">
        {hint ? (
          <Tooltip text={hint}>
            <button type="button" className="cursor-help rounded-sm">
              {term}
            </button>
          </Tooltip>
        ) : (
          term
        )}
      </dt>
      <dd className={clsx("selectable mt-0.5 text-[1.0625rem] leading-6 font-semibold tabular", tone === "bad" ? "text-bad" : tone === "warn" && "text-warn")}>
        {value === null ? "—" : unit === "ms" ? t("{value} ms", { value }) : t("{value}%", { value })}
      </dd>
    </div>
  );
}

/** A nice round top for the axis, a little above most samples. */
function axisTop(samples: Sample[]): number {
  const answered = samples.map((sample) => sample.ms).filter((ms): ms is number => ms !== null).sort((a, b) => a - b);
  if (!answered.length) return 100;
  const high = answered[Math.floor(answered.length * 0.98)] * 1.25;
  const steps = [25, 50, 100, 150, 200, 300, 500, 1000, 2000];
  return steps.find((step) => step >= high) ?? 2000;
}

/** A smooth line through the points that never goes past one. */
function curve(points: [number, number][]): string {
  return points
    .map(([px, py], index) => {
      if (index === 0) return `M${px.toFixed(2)} ${py.toFixed(2)}`;
      const [bx, by] = points[index - 1];
      const middle = ((bx + px) / 2).toFixed(2);
      return `C${middle} ${by.toFixed(2)} ${middle} ${py.toFixed(2)} ${px.toFixed(2)} ${py.toFixed(2)}`;
    })
    .join(" ");
}

/** The last samples as a line. The pointer reads out the sample nearest to it. */
function Chart({ samples, running, route }: { samples: Sample[]; running: boolean; route: string }) {
  const [pointed, setPointed] = useState<number | null>(null);
  const color = palette.accent;
  const span = SPANS.find((size) => samples.length <= size) ?? SPANS[SPANS.length - 1];
  const shown = samples.slice(-span);
  const top = axisTop(shown);
  const offset = span - shown.length;
  const x = (index: number) => ((offset + index) / (span - 1)) * 100;
  const y = (ms: number) => Math.max(2, 100 - (ms / top) * 100);

  const line: string[] = [];
  const area: string[] = [];
  let run: [number, number][] = [];
  const flush = () => {
    if (run.length) {
      line.push(curve(run));
      area.push(
        `${curve(run)} L${run[run.length - 1][0].toFixed(2)} 100 L${run[0][0].toFixed(2)} 100 Z`,
      );
    }
    run = [];
  };
  shown.forEach((sample, index) => {
    if (sample.ms === null) flush();
    else run.push([x(index), y(sample.ms)]);
  });
  flush();

  const changes = shown
    .map((sample, index) => ({ index, sample }))
    .filter(({ sample, index }) => index > 0 && sample.route !== shown[index - 1].route);
  const lost = shown.map((sample, index) => ({ index, sample })).filter(({ sample }) => sample.ms === null);
  // By time, so that the reading stays on its sample while the line moves on.
  const at = pointed === null ? -1 : shown.findIndex((sample) => sample.at === pointed);
  const end = shown[shown.length - 1];
  const read = at < 0 ? undefined : shown[at];
  const point = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const index = Math.round(((event.clientX - box.left) / box.width) * (span - 1)) - offset;
    setPointed(shown.length ? shown[Math.min(shown.length - 1, Math.max(0, index))].at : null);
  };
  const gradientId = `fill-${useId().replace(/:/g, "")}`;

  return (
    <div className="mt-[22px]">
    <div className="relative h-[clamp(140px,25vh,300px)]" onPointerMove={point} onPointerLeave={() => setPointed(null)}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 size-full" aria-hidden>
        <defs>
          <linearGradient id={gradientId} x1="0" x2="0" y1="0" y2="1">
            <stop offset="0" style={{ stopColor: color }} stopOpacity="0.14" />
            <stop offset="1" style={{ stopColor: color }} stopOpacity="0" />
          </linearGradient>
        </defs>
        {area.map((d, index) => (
          <path key={`a${index}`} d={d} fill={`url(#${gradientId})`} />
        ))}
        {line.map((d, index) => (
          <path
            key={`l${index}`}
            d={d}
            fill="none"
            style={{ stroke: color }}
            strokeWidth={2.5}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
            className="transition-[stroke] duration-500"
          />
        ))}
        {lost.map(({ index }) => (
          <line key={`x${index}`} x1={x(index)} x2={x(index)} y1={86} y2={100} style={{ stroke: palette.bad }} strokeWidth={2} vectorEffect="non-scaling-stroke" />
        ))}
        {changes.map(({ index }) => (
          <line
            key={`r${index}`}
            x1={x(index)}
            x2={x(index)}
            y1={0}
            y2={100}
            style={{ stroke: palette.fg3 }}
            strokeOpacity={0.7}
            strokeDasharray="2 3"
            strokeWidth={1}
            vectorEffect="non-scaling-stroke"
          />
        ))}
      </svg>
      {changes.map(({ index, sample }) => (
        <span
          key={`t${index}`}
          className={clsx(
            "absolute top-5 rounded bg-bg-3 px-1.5 py-0.5 text-[0.6875rem] whitespace-nowrap text-fg-2",
            x(index) > 80 ? "-translate-x-[calc(100%+4px)]" : x(index) < 20 ? "translate-x-1" : "-translate-x-1/2",
          )}
          style={{ left: `${x(index)}%` }}
        >
          {routeWord(sample.route)}
        </span>
      ))}
      {read && (
        <div aria-hidden className="pointer-events-none absolute inset-y-0 w-px bg-fg-3" style={{ left: `${x(at)}%` }}>
          {read.ms !== null && (
            <span className="absolute -left-[4.5px] size-[10px] -translate-y-1/2 rounded-full border-2 border-bg-0" style={{ top: `${y(read.ms)}%`, background: color }} />
          )}
          <span className={clsx("glass absolute top-1 rounded-lg px-2.5 py-1.5 whitespace-nowrap", x(at) > 70 ? "right-2" : "left-2")}>
            <span className="block text-[0.8125rem] font-semibold tabular">{read.ms === null ? <span className="text-bad">{t("lost")}</span> : ms(read.ms, 1)}</span>
            <span className="block text-[0.6875rem] text-fg-2 tabular">{clock(read.at)}</span>
          </span>
        </div>
      )}
      {!read && end && end.ms !== null && (
        <span aria-hidden className="absolute -mr-[7px] size-[14px] -translate-y-1/2 rounded-full border-2 border-bg-0 right-0" style={{ top: `${y(end.ms)}%`, background: color }} />
      )}
      <AnimatePresence>
        {shown.length === 0 && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="absolute inset-0 grid place-items-center text-[0.8125rem] text-fg-3"
          >
            {running ? (
              t("Waiting for the first answer")
            ) : (
              <span className="flex flex-col items-center gap-3">
                <Button size="lg" variant="primary" onClick={monitor.start}>
                  <Play className="size-4" aria-hidden />
                  {t("Start")}
                </Button>
                {route === "Direct" ? t("Start to measure through your direct connection.") : t("Start to measure through {route}.", { route: routeWord(route) })}
              </span>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
    <div aria-hidden className={clsx("mt-2 flex justify-between text-[0.75rem] text-fg-3", shown.length === 0 && "invisible")}>
      <span>{span === 30 ? t("30 seconds ago") : span === 60 ? t("1 minute ago") : t("2 minutes ago")}</span>
      <span>{t("Now")}</span>
    </div>
    </div>
  );
}

function Hosts({ targets, selected, onSelect }: { targets: Target[]; selected?: string; onSelect(host: string): void }) {
  const [adding, setAdding] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const add = (event: FormEvent) => {
    event.preventDefault();
    const host = cleanHost(adding);
    const refused = monitor.add(adding);
    if (refused === "empty") return;
    if (refused === "duplicate") {
      // It is in the list already: Show it instead of saying no.
      onSelect(host);
    } else if (refused === "invalid") {
      setProblem(t("{host} isn't a host name or an address. Write it as in example.com or 1.1.1.1, without https:// or a path.", { host: adding.trim() }));
      return;
    } else {
      onSelect(host);
    }
    setProblem(null);
    setAdding("");
  };

  return (
    <section aria-label={t("Hosts")} className="mt-[22px] shrink-0">
      <ul className="card overflow-hidden px-5 [&>li+li]:border-t [&>li+li]:border-line">
        {targets.map((target) => (
          <HostRow
            key={target.host}
            host={target.host}
            samples={target.samples}
            stats={summarize(target.samples.slice(-WINDOW))}
            here={target.host === selected}
            onSelect={() => onSelect(target.host)}
            onRemove={targets.length > 1 ? () => monitor.remove(target.host) : undefined}
          />
        ))}
        <li>
          <form onSubmit={add} className="flex h-12 items-center gap-2.5">
            <Plus className="size-4 shrink-0 text-fg-3" aria-hidden />
            <input
              value={adding}
              onChange={(event) => {
                setAdding(event.target.value);
                setProblem(null);
              }}
              placeholder={t("Add a host, such as a game server")}
              aria-label={t("Add a host")}
              aria-invalid={problem !== null}
              spellCheck={false}
              autoCapitalize="off"
              className="h-7 min-w-0 flex-1 bg-transparent text-[0.875rem] text-fg outline-none placeholder:text-fg-3"
            />
            {adding.trim() && (
              <Button size="sm" variant="ghost" type="submit">
                {t("Add")}
              </Button>
            )}
          </form>
        </li>
      </ul>
      {problem && (
        <p role="alert" className="mt-1.5 px-3 text-[0.75rem] text-warn">
          {problem}
        </p>
      )}
    </section>
  );
}

function HostRow({ host, samples, stats, here, onSelect, onRemove }: { host: string; samples: Sample[]; stats: SeriesStats; here: boolean; onSelect(): void; onRemove?: () => void }) {
  const last = samples[samples.length - 1];
  const grade = quality(stats);
  return (
    <li className="group relative flex h-12 items-center gap-3">
      <button
        type="button"
        onClick={onSelect}
        aria-current={here ? "true" : undefined}
        className={clsx("min-w-0 flex-1 truncate text-left text-[0.875rem] after:absolute after:inset-0", here ? "font-semibold" : "hover:text-accent")}
      >
        {host}
      </button>
      {onRemove && (
        <span className="relative z-10">
          <IconButton label={t("Remove {host}", { host })} onClick={onRemove} className="!size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100">
            <X className="size-3.5" aria-hidden />
          </IconButton>
        </span>
      )}
      {(grade === "fair" || grade === "poor") && (
        <span className={clsx("text-[0.75rem]", grade === "poor" ? "text-bad" : "text-warn")}>{grade === "poor" ? t("Poor") : t("Uneven")}</span>
      )}
      <span className={clsx("selectable min-w-16 text-right text-[0.875rem] tabular", here ? "font-semibold" : "text-fg-3", last?.ms === null && "!text-bad")}>
        {!last ? "—" : last.ms === null ? t("lost") : ms(last.ms)}
      </span>
    </li>
  );
}
