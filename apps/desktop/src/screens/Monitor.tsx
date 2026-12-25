import clsx from "clsx";
import { Pause, Play, Plus, RotateCcw, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useMemo, useState, type FormEvent } from "react";
import { AnimatedNumber, Button, IconButton, PageHeader, Sparkline, StatusDot, Tooltip } from "../components/ui";
import { quality, summarize, WINDOW, type Monitor as MonitorState, type Quality, type Sample, type SeriesStats } from "../monitor";
import { LoadTest } from "./LoadTest";
import type { Backend } from "../types";
import { palette } from "../palette";
import { t } from "../i18n";

/** Samples on the chart: the last two minutes. */
const SHOWN = 120;

const qualityColor: Record<Quality, string> = { good: palette.ok, fair: palette.warn, poor: palette.bad, none: palette.fg3 };
const qualityWord: Record<Quality, string> = { good: "Steady", fair: "Uneven", poor: "Poor", none: "No data" };

const fmt = (value: number | null, digits = 0) => (value === null ? "—" : value.toFixed(digits));

export function Monitor({ monitor, route, backend }: { monitor: MonitorState; route: string; backend: Backend | null }) {
  const { targets, running } = monitor;
  const [chosen, setChosen] = useState(targets[0]?.host ?? "");
  const selected = targets.find((target) => target.host === chosen) ?? targets[0];
  const hasData = targets.some((target) => target.samples.length > 0);

  return (
    <div className="flex min-h-full flex-col px-6 pt-5 pb-5">
      <PageHeader
        title={t("Monitor")}
        description={t("Connection time, jitter, and loss to each host, measured once a second.")}
        actions={
          <div className="flex items-center gap-1.5">
            <IconButton label={t("Clear measurements")} onClick={monitor.clear} disabled={!hasData}>
              <RotateCcw className="size-3.5" aria-hidden />
            </IconButton>
            {running ? (
              <Button onClick={monitor.pause}>
                <Pause className="size-3.5" aria-hidden />
                {t("Pause")}
              </Button>
            ) : (
              <Button variant="primary" onClick={monitor.start} disabled={targets.length === 0}>
                <Play className="size-3.5" aria-hidden />
                {hasData ? t("Resume") : t("Start")}
              </Button>
            )}
          </div>
        }
      />

      {selected && <Focus host={selected.host} samples={selected.samples} running={running} route={route} />}

      <Hosts monitor={monitor} selected={selected?.host} onSelect={setChosen} />

      {backend && <LoadTest backend={backend} route={route} />}

      <p className="mt-auto pt-4 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Each sample opens a TCP connection to port 443: setup time, not ICMP ping. A lost sample is an attempt that failed or took over two seconds. Samples take this computer's own route: through WARP while a whole-computer WARP profile is on, directly otherwise. Summary numbers cover the last minute; nothing is stored after you quit.",
        )}
      </p>
    </div>
  );
}

function Focus({ host, samples, running, route }: { host: string; samples: Sample[]; running: boolean; route: string }) {
  const stats = useMemo(() => summarize(samples.slice(-WINDOW)), [samples]);
  const grade = quality(stats);
  const color = qualityColor[grade];
  const last = samples[samples.length - 1];

  return (
    <section
      aria-label={t("{host} over time", { host })}
      className="shrink-0 overflow-hidden rounded-xl bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)]"
    >
      <div className="flex items-end justify-between gap-6 px-4 pt-3.5">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <StatusDot color={color} size={6} pulse={running && grade !== "none"} />
            <span className="truncate font-mono text-[12px] text-fg-2">{host}</span>
            <span className="text-[11.5px]" style={{ color }}>
              {t(qualityWord[grade])}
            </span>
          </div>
          <p className="mt-1 font-mono text-[28px] leading-8 tracking-[-0.03em] tabular" aria-live="off">
            {last ? (
              last.ms !== null ? (
                <AnimatedNumber value={last.ms} suffix=" ms" />
              ) : (
                <span className="text-bad">{t("lost")}</span>
              )
            ) : (
              <span className="text-fg-3">— ms</span>
            )}
          </p>
        </div>
        <dl className="grid shrink-0 grid-cols-6 gap-x-5 pb-1">
          <Stat term={t("Average")} value={fmt(stats.avg)} unit="ms" />
          <Stat term={t("Min")} value={fmt(stats.min)} unit="ms" />
          <Stat term={t("Max")} value={fmt(stats.max)} unit="ms" />
          <Stat term={t("95th")} value={fmt(stats.p95)} unit="ms" hint={t("95 of 100 samples were this fast or faster")} />
          <Stat
            term={t("Jitter")}
            value={fmt(stats.jitter, 1)}
            unit="ms"
            hint={t("Average change between one sample and the next. Voice and games feel it before they feel latency.")}
            tone={stats.jitter !== null && stats.jitter > 30 ? "bad" : stats.jitter !== null && stats.jitter > 10 ? "warn" : undefined}
          />
          <Stat
            term={t("Loss")}
            value={stats.sent ? fmt(stats.lossPercent, stats.lossPercent > 0 && stats.lossPercent < 10 ? 1 : 0) : "—"}
            unit="%"
            hint={t("{lost} of {sent} samples in the last minute were lost", { lost: stats.lost, sent: stats.sent })}
            tone={stats.lossPercent >= 5 ? "bad" : stats.lossPercent > 0 ? "warn" : undefined}
          />
        </dl>
      </div>
      <Chart samples={samples} color={color} running={running} route={route} />
    </section>
  );
}

function Stat({
  term,
  value,
  unit,
  hint,
  tone,
}: {
  term: string;
  value: string;
  unit: string;
  hint?: string;
  tone?: "warn" | "bad";
}) {
  const body = (
    <div className="text-right">
      <dt className={clsx("text-[11px] text-fg-3", hint && "underline decoration-fg-3/40 decoration-dotted underline-offset-2")}>{term}</dt>
      <dd className={clsx("font-mono text-[13px] tabular", tone === "bad" ? "text-bad" : tone === "warn" ? "text-warn" : "text-fg")}>
        {value}
        {value !== "—" && <span className="ml-0.5 text-[11px] text-fg-3">{unit}</span>}
      </dd>
    </div>
  );
  return hint ? (
    <Tooltip text={hint}>
      <span tabIndex={0} className="rounded-sm">
        {body}
      </span>
    </Tooltip>
  ) : (
    body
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

function Chart({ samples, color, running, route }: { samples: Sample[]; color: string; running: boolean; route: string }) {
  const shown = samples.slice(-SHOWN);
  const top = axisTop(shown);
  const height = 132;
  const offset = SHOWN - shown.length;
  const x = (index: number) => ((offset + index) / (SHOWN - 1)) * 100;
  const y = (ms: number) => Math.max(2, 100 - (ms / top) * 100);

  const line: string[] = [];
  const area: string[] = [];
  let run: [number, number][] = [];
  const flush = () => {
    if (run.length) {
      line.push(run.map(([px, py], index) => `${index ? "L" : "M"}${px.toFixed(2)} ${py.toFixed(2)}`).join(" "));
      area.push(
        `M${run[0][0].toFixed(2)} 100 ` +
          run.map(([px, py]) => `L${px.toFixed(2)} ${py.toFixed(2)}`).join(" ") +
          ` L${run[run.length - 1][0].toFixed(2)} 100 Z`,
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
  const gradientId = `fill-${color.slice(1)}`;

  return (
    <div className="relative mt-3" style={{ height }}>
      {/* Grid and axis labels, in HTML so the text stays crisp. */}
      {[0.5, 1].map((share) => (
        <div
          key={share}
          className="absolute inset-x-0 border-t border-dashed border-line"
          style={{ top: `${(1 - share) * 100}%` }}
        >
          <span className="absolute -top-2 right-2 bg-bg-1 px-1 font-mono text-[10px] text-fg-3 tabular">
            {Math.round(top * share)} ms
          </span>
        </div>
      ))}
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 size-full" aria-hidden>
        <defs>
          <linearGradient id={gradientId} x1="0" x2="0" y1="0" y2="1">
            <stop offset="0" stopColor={color} stopOpacity="0.22" />
            <stop offset="1" stopColor={color} stopOpacity="0" />
          </linearGradient>
        </defs>
        {area.map((d, index) => (
          <path key={`a${index}`} d={d} fill={`url(#${gradientId})`} />
        ))}
        {/* The trace is drawn like light in a fibre: a soft glow under a bright core. */}
        {line.map((d, index) => (
          <path
            key={`g${index}`}
            d={d}
            fill="none"
            style={{ stroke: color }}
            strokeOpacity={0.22}
            strokeWidth={5}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
            className="transition-[stroke] duration-500"
          />
        ))}
        {line.map((d, index) => (
          <path
            key={`l${index}`}
            d={d}
            fill="none"
            style={{ stroke: color }}
            strokeWidth={1.5}
            strokeLinejoin="round"
            vectorEffect="non-scaling-stroke"
            className="transition-[stroke] duration-500"
          />
        ))}
        {lost.map(({ index }) => (
          <line key={`x${index}`} x1={x(index)} x2={x(index)} y1={86} y2={100} stroke={palette.bad} strokeWidth={2} vectorEffect="non-scaling-stroke" />
        ))}
        {changes.map(({ index }) => (
          <line
            key={`r${index}`}
            x1={x(index)}
            x2={x(index)}
            y1={0}
            y2={100}
            stroke="rgb(190 205 255 / 0.32)"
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
            "absolute top-5 rounded bg-bg-3 px-1.5 py-0.5 text-[10.5px] whitespace-nowrap text-fg-2",
            x(index) > 80 ? "-translate-x-[calc(100%+4px)]" : x(index) < 20 ? "translate-x-1" : "-translate-x-1/2",
          )}
          style={{ left: `${x(index)}%` }}
        >
          {t(sample.route)}
        </span>
      ))}
      <span className="absolute bottom-1.5 left-2 font-mono text-[10px] text-fg-3">{t("-2 min")}</span>
      <span className="absolute right-2 bottom-1.5 font-mono text-[10px] text-fg-3">{t("now")}</span>
      <AnimatePresence>
        {shown.length === 0 && (
          <motion.p
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="absolute inset-0 grid place-items-center text-[12.5px] text-fg-3"
          >
            {running
              ? t("Waiting for the first answer")
              : route === "Direct"
                ? t("Start to measure through your direct connection.")
                : t("Start to measure through {route}.", { route: t(route) })}
          </motion.p>
        )}
      </AnimatePresence>
    </div>
  );
}

function Hosts({ monitor, selected, onSelect }: { monitor: MonitorState; selected?: string; onSelect(host: string): void }) {
  const [adding, setAdding] = useState("");
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!/^[a-z0-9.:-]+$/i.test(adding.trim())) return;
    monitor.add(adding);
    onSelect(adding.trim().toLowerCase());
    setAdding("");
  };

  return (
    <section aria-label={t("Hosts")} className="mt-4">
      <div className="grid h-6 grid-cols-[minmax(0,1fr)_64px_64px_56px_48px_28px] items-center gap-3 px-3 text-[11px] text-fg-3">
        <span>{t("Host")}</span>
        <span />
        <span className="text-right">{t("Average")}</span>
        <span className="text-right">{t("Jitter")}</span>
        <span className="text-right">{t("Loss")}</span>
        <span />
      </div>
      <ul className="overflow-hidden rounded-lg bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] [&>li+li]:border-t [&>li+li]:border-line">
        {monitor.targets.map((target) => (
          <HostRow
            key={target.host}
            host={target.host}
            samples={target.samples}
            stats={summarize(target.samples.slice(-WINDOW))}
            here={target.host === selected}
            onSelect={() => onSelect(target.host)}
            onRemove={monitor.targets.length > 1 ? () => monitor.remove(target.host) : undefined}
          />
        ))}
        <li>
          <form onSubmit={add} className="flex h-9 items-center gap-2 px-3">
            <Plus className="size-3.5 shrink-0 text-fg-3" aria-hidden />
            <input
              value={adding}
              onChange={(event) => setAdding(event.target.value)}
              placeholder={t("Add a host, such as a game server")}
              aria-label={t("Add a host")}
              spellCheck={false}
              className="h-7 min-w-0 flex-1 bg-transparent font-mono text-[12px] text-fg outline-none placeholder:font-sans placeholder:text-fg-3"
            />
            {adding.trim() && (
              <Button size="sm" variant="ghost" type="submit">
                {t("Add")}
              </Button>
            )}
          </form>
        </li>
      </ul>
    </section>
  );
}

function HostRow({
  host,
  samples,
  stats,
  here,
  onSelect,
  onRemove,
}: {
  host: string;
  samples: Sample[];
  stats: SeriesStats;
  here: boolean;
  onSelect(): void;
  onRemove?: () => void;
}) {
  const grade = quality(stats);
  return (
    <li
      className={clsx(
        "group relative grid h-9 grid-cols-[minmax(0,1fr)_64px_64px_56px_48px_28px] items-center gap-3 px-3 transition-colors",
        here ? "bg-bg-2" : "hover:bg-bg-2/60",
      )}
    >
      {here && <span className="absolute inset-y-1.5 left-0 w-[2px] rounded-r bg-accent" aria-hidden />}
      <button onClick={onSelect} aria-pressed={here} className="flex min-w-0 items-center gap-2.5 text-left after:absolute after:inset-0">
        <StatusDot color={qualityColor[grade]} size={6} />
        <span className="truncate font-mono text-[12.5px]">{host}</span>
      </button>
      <span className="pointer-events-none">
        <Sparkline values={samples.slice(-WINDOW).map((sample) => sample.ms)} color={qualityColor[grade]} width={64} />
      </span>
      <Num value={fmt(stats.avg)} unit="ms" />
      <Num value={fmt(stats.jitter, 1)} unit="ms" tone={stats.jitter !== null && stats.jitter > 30 ? "bad" : stats.jitter !== null && stats.jitter > 10 ? "warn" : undefined} />
      <Num
        value={stats.sent ? fmt(stats.lossPercent) : "—"}
        unit="%"
        tone={stats.lossPercent >= 5 ? "bad" : stats.lossPercent > 0 ? "warn" : undefined}
      />
      <span className="relative z-10">
        {onRemove && (
          <IconButton label={t("Remove {host}", { host })} onClick={onRemove} className="size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100">
            <X className="size-3.5" aria-hidden />
          </IconButton>
        )}
      </span>
    </li>
  );
}

function Num({ value, unit, tone }: { value: string; unit: string; tone?: "warn" | "bad" }) {
  return (
    <span className={clsx("text-right font-mono text-[12px] tabular", tone === "bad" ? "text-bad" : tone === "warn" ? "text-warn" : "text-fg-2")}>
      {value}
      {value !== "—" && <span className="ml-0.5 text-[10.5px] text-fg-3">{unit}</span>}
    </span>
  );
}
