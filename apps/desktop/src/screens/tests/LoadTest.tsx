import clsx from "clsx";
import { Gauge } from "lucide-react";
import { motion } from "motion/react";
import { Button, CopyReport, SectionLabel } from "../../components/ui";
import { dateTime, ms, num } from "../../format";
import { palette } from "../../palette";
import { fromBackend, msg, t } from "../../i18n";
import { rich } from "../../rich";
import { cancelRun, startLoad, useRuns, wasCanceled, type LoadRun } from "../../runs";
import { routeLine, routeWord } from "../../trace";
import type { Backend, LoadPhase, LoadReport, LoadSample } from "../../types";

const phaseColor: Record<LoadPhase, string> = {
  idle: palette.fg3,
  download: palette.tide,
  upload: palette.accent,
};

const phaseName: Record<LoadPhase, string> = { idle: msg("Idle"), download: msg("Download"), upload: msg("Upload") };
const measuringName: Record<LoadPhase, string> = { idle: msg("Measuring idle"), download: msg("Measuring download"), upload: msg("Measuring upload") };

/** Rough length of each phase, for the progress strip (seconds). */
const LENGTHS: Record<LoadPhase, number> = { idle: 4, download: 9, upload: 9 };

/** What the grade means, in a sentence or two. */
function advice(grade: string): string {
  if (["C", "D", "F"].includes(grade)) {
    return t(
      "Latency climbs a lot while the line is busy, so a download or an upload makes games and calls lag. The usual fix is on the router: Turn on Smart Queue Management (often called SQM, Smart QoS, fq_codel, or Cake). Without it, capping speed a little below the line's in the router's QoS settings helps.",
    );
  }
  return grade === "B"
    ? t("Latency rises a little under load. Most calls and games won't notice; competitive games might during big downloads.")
    : t("Latency barely moves when the line is busy: The router manages its queue well.");
}

/** The load test's result as plain text, for the clipboard. */
function loadText(run: LoadRun, report: LoadReport): string {
  const lines = [t("Latency under load"), `${dateTime(run.at)} - ${routeLine(run.route)}`, ""];
  if (report.grade) lines.push(t("Grade: {grade}", { grade: report.grade }));
  if (report.addedMs !== null) lines.push(t("+{added} when busy", { added: ms(report.addedMs) }));
  if (report.rpm !== null) lines.push(t("{rpm} round trips a minute", { rpm: num(report.rpm) }));
  for (const phase of [report.idle, report.download, report.upload]) {
    if (phase.medianMs === null) continue;
    lines.push(
      phase.mbps === null
        ? t("{phase}: {latency}", { phase: t(phaseName[phase.phase]), latency: ms(phase.medianMs) })
        : t("{phase}: {latency}, {speed} Mbit/s", { phase: t(phaseName[phase.phase]), latency: ms(phase.medianMs), speed: num(phase.mbps) }),
    );
  }
  if (report.grade) lines.push("", advice(report.grade));
  return lines.join("\n");
}

/**
 * Bufferbloat: how much slower the connection answers while it's busy.
 * Netwend fills the line from Cloudflare's speed test servers and times
 * small connections to 1.1.1.1 throughout.
 */
export function LoadTest({ backend, route }: { backend: Backend; route: string }) {
  const { active, canceling, load } = useRuns();
  const running = active === "load";
  const samples = load?.samples ?? [];
  const report = load?.report ?? null;
  const failure = load?.failure ?? null;
  const phase = samples[samples.length - 1]?.phase ?? "idle";
  const finished = report !== null && !report.error;

  return (
    <section aria-labelledby="load-label">
      <SectionLabel
        aside={
          <span className="flex items-center gap-1.5">
            {running && (
              <span className="text-[0.75rem] text-fg-3" role="status">
                {t(measuringName[phase])}
              </span>
            )}
            {finished && load && !running && <CopyReport text={() => loadText(load, report)} />}
            {running ? (
              <Button size="sm" busy={canceling} onClick={() => void cancelRun(backend)}>
                {t("Cancel")}
              </Button>
            ) : (
              <Button size="sm" variant={load ? "ghost" : "primary"} disabled={active !== null} onClick={() => void startLoad(backend, route)}>
                <Gauge className="size-3" aria-hidden />
                {load ? t("Measure again") : t("Measure")}
              </Button>
            )}
          </span>
        }
      >
        <span id="load-label">{t("Latency under load")}</span>
      </SectionLabel>

      <div className="rounded-xl bg-bg-1 p-4 shadow-[inset_0_0_0_1px_var(--color-line)]">
        {!load ? (
          <p className="max-w-[62ch] text-[0.78125rem] leading-relaxed text-fg-3">
            {t(
              "Games and calls stutter when the line is busy and the router queues too much: That's bufferbloat. This test times connections while idle, then while downloading and uploading as fast as the line allows. It takes about 25 seconds and moves test data, a few hundred megabytes on a fast line.",
            )}
            {active === "route" && " " + t("A route trace is running. The test can start when it ends.")}
          </p>
        ) : (
          <>
            <Phases samples={samples} running={running} />
            <Scatter samples={samples} />
            {report && <Result report={report} route={load.route} />}
          </>
        )}
        {failure && (
          <p role="alert" className="selectable mt-3 font-mono text-[0.75rem] text-bad">
            {fromBackend(failure)}
          </p>
        )}
      </div>
    </section>
  );
}

function Phases({ samples, running }: { samples: LoadSample[]; running: boolean }) {
  const current = samples[samples.length - 1]?.phase;
  const order: LoadPhase[] = ["idle", "download", "upload"];
  const reached = current ? order.indexOf(current) : running ? 0 : -1;
  return (
    <div className="mb-3 flex gap-1.5" aria-hidden>
      {order.map((phase, index) => {
        const count = samples.filter((sample) => sample.phase === phase).length;
        const share = index < reached || !running ? (count ? 1 : 0) : index === reached ? Math.min(1, count / (LENGTHS[phase] * 4)) : 0;
        return (
          <div key={phase} className="flex-1" style={{ flexGrow: LENGTHS[phase] }}>
            <div className="h-1 overflow-hidden rounded-full bg-bg-3">
              <motion.div
                className="h-full rounded-full"
                style={{ background: phaseColor[phase] }}
                animate={{ width: `${share * 100}%` }}
                transition={{ duration: 0.3 }}
              />
            </div>
            <span className={clsx("mt-1 block text-[0.6875rem]", index === reached && running ? "text-fg" : "text-fg-3")}>
              {t(phaseName[phase])}
            </span>
          </div>
        );
      })}
    </div>
  );
}

const WIDTH = 640;
const HEIGHT = 120;

/** Every sample as a dot, colored by phase, on a shared time axis. */
function Scatter({ samples }: { samples: LoadSample[] }) {
  const total = (LENGTHS.idle + LENGTHS.download + LENGTHS.upload) * 1000;
  const end = Math.max(total, samples[samples.length - 1]?.atMs ?? 0);
  const top = Math.max(50, ...samples.map((sample) => sample.ms ?? 0)) * 1.1;
  const x = (at: number) => (at / end) * WIDTH;
  const y = (ms: number) => HEIGHT - (ms / top) * HEIGHT;
  const idle = samples.filter((sample) => sample.phase === "idle" && sample.ms !== null).map((sample) => sample.ms!);
  const baseline = idle.length ? [...idle].sort((a, b) => a - b)[Math.floor(idle.length / 2)] : null;
  return (
    <div className="relative">
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} className="h-[120px] w-full" preserveAspectRatio="none" role="img" aria-label={t("Latency samples over the test")}>
        {[0.25, 0.5, 0.75].map((line) => (
          <line key={line} x1={0} x2={WIDTH} y1={HEIGHT * line} y2={HEIGHT * line} style={{ stroke: "var(--color-line)" }} strokeWidth={1} vectorEffect="non-scaling-stroke" />
        ))}
        {baseline !== null && (
          <line x1={0} x2={WIDTH} y1={y(baseline)} y2={y(baseline)} style={{ stroke: palette.fg3 }} strokeDasharray="3 4" strokeWidth={1} vectorEffect="non-scaling-stroke" />
        )}
        {samples.map((sample, index) =>
          sample.ms === null ? (
            <line
              key={index}
              x1={x(sample.atMs)}
              x2={x(sample.atMs)}
              y1={0}
              y2={HEIGHT}
              style={{ stroke: palette.bad }}
              strokeOpacity={0.35}
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
          ) : (
            <circle key={index} cx={x(sample.atMs)} cy={y(sample.ms)} r={2.4} style={{ fill: phaseColor[sample.phase] }} opacity={0.9} />
          ),
        )}
      </svg>
      <span className="pointer-events-none absolute top-0 left-0 font-mono text-[0.65625rem] text-fg-3 tabular">{ms(top)}</span>
    </div>
  );
}

const gradeTone: Record<string, string> = {
  "A+": "text-ok",
  A: "text-ok",
  B: "text-tide",
  C: "text-warn",
  D: "text-bad",
  F: "text-bad",
};

function Result({ report, route }: { report: LoadReport; route: string }) {
  if (wasCanceled(report)) return <p className="mt-3 text-[0.78125rem] text-fg-3">{t("Canceled before the test finished.")}</p>;
  if (report.error) {
    return (
      <p role="alert" className="selectable mt-3 text-[0.78125rem] text-warn">
        {fromBackend(report.error)}
      </p>
    );
  }
  const grade = report.grade ?? "-";
  return (
    <div className="mt-4 flex flex-wrap items-start gap-x-8 gap-y-4 border-t border-line pt-4">
      <div className="flex items-baseline gap-3">
        <span className={clsx("selectable text-[2.5rem] leading-none font-semibold tracking-[-0.03em]", gradeTone[grade] ?? "text-fg")}>{grade}</span>
        <span className="selectable text-[0.78125rem] text-fg-2">
          {report.addedMs !== null && rich("+{added} when busy", { added: <span className="font-mono text-fg tabular">{ms(report.addedMs)}</span> })}
          {report.rpm !== null && <span className="block text-fg-3">{t("{rpm} round trips a minute", { rpm: num(report.rpm) })}</span>}
        </span>
      </div>
      <dl className="selectable flex gap-6">
        {[report.idle, report.download, report.upload].map((phase) => (
          <div key={phase.phase}>
            <dt className="flex items-center gap-1.5 text-[0.71875rem] text-fg-3">
              <span className="size-1.5 rounded-full" style={{ background: phaseColor[phase.phase] }} aria-hidden />
              {t(phaseName[phase.phase])}
            </dt>
            <dd className="mt-0.5 font-mono text-[0.8125rem] text-fg tabular">{phase.medianMs !== null ? ms(phase.medianMs) : "—"}</dd>
            {phase.mbps !== null && <dd className="font-mono text-[0.71875rem] text-fg-3 tabular">{t("{speed} Mbit/s", { speed: num(phase.mbps) })}</dd>}
          </div>
        ))}
      </dl>
      <p className="basis-full text-[0.78125rem] leading-relaxed text-fg-2">
        {advice(grade)}
        {route !== "Direct" &&
          " " + t("Measured through {route}, which adds its own tunnel; turn it off to see your line itself.", { route: routeWord(route) })}
      </p>
    </div>
  );
}
