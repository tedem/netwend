import clsx from "clsx";
import { Gauge } from "lucide-react";
import { motion } from "motion/react";
import { useState } from "react";
import { errorMessage } from "../api";
import { Button, SectionLabel } from "../components/ui";
import { palette } from "../palette";
import { t } from "../i18n";
import type { Backend, LoadPhase, LoadReport, LoadSample } from "../types";

const phaseColor: Record<LoadPhase, string> = {
  idle: palette.fg3,
  download: palette.tide,
  upload: palette.accent,
};

const phaseName: Record<LoadPhase, string> = { idle: "Idle", download: "Download", upload: "Upload" };
const measuringName: Record<LoadPhase, string> = { idle: "Measuring idle", download: "Measuring download", upload: "Measuring upload" };

/** Rough length of each phase, for the progress strip (seconds). */
const LENGTHS: Record<LoadPhase, number> = { idle: 4, download: 9, upload: 9 };

/**
 * Bufferbloat: how much slower the connection answers while it's busy.
 * Netwend fills the line from Cloudflare's speed test servers and times
 * small connections to 1.1.1.1 throughout.
 */
export function LoadTest({ backend, route }: { backend: Backend; route: string }) {
  const [samples, setSamples] = useState<LoadSample[]>([]);
  const [report, setReport] = useState<LoadReport | null>(null);
  const [running, setRunning] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  async function run() {
    setRunning(true);
    setSamples([]);
    setReport(null);
    setFailure(null);
    try {
      setReport(await backend.loadTest((sample) => setSamples((current) => [...current, sample])));
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setRunning(false);
    }
  }

  const phase = samples[samples.length - 1]?.phase ?? "idle";

  return (
    <section aria-labelledby="load-label" className="mt-6">
      <SectionLabel
        aside={
          <Button size="sm" variant={report ? "ghost" : "primary"} onClick={() => void run()} busy={running}>
            {!running && <Gauge className="size-3" aria-hidden />}
            {running ? t(measuringName[phase]) : report ? t("Measure again") : t("Measure")}
          </Button>
        }
      >
        <span id="load-label">{t("Latency under load")}</span>
      </SectionLabel>

      <div className="rounded-xl bg-bg-1 p-4 shadow-[inset_0_0_0_1px_var(--color-line)]">
        {!running && !report && !failure ? (
          <p className="max-w-[62ch] text-[12.5px] leading-relaxed text-fg-3">
            {t(
              "Games and calls stutter when the line is busy and the router queues too much: That's bufferbloat. This test times connections while idle, then while downloading and uploading as fast as the line allows. It takes about 25 seconds and moves test data, a few hundred megabytes on a fast line.",
            )}
          </p>
        ) : (
          <>
            <Phases samples={samples} running={running} />
            <Scatter samples={samples} />
            {report && <Result report={report} route={route} />}
          </>
        )}
        {failure && <p className="selectable mt-3 font-mono text-[12px] text-bad">{failure}</p>}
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
            <span className={clsx("mt-1 block text-[11px]", index === reached && running ? "text-fg" : "text-fg-3")}>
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

/** Every sample as a dot, coloured by phase, on a shared time axis. */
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
              stroke={palette.bad}
              strokeOpacity={0.35}
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
          ) : (
            <circle key={index} cx={x(sample.atMs)} cy={y(sample.ms)} r={2.4} style={{ fill: phaseColor[sample.phase] }} opacity={0.9} />
          ),
        )}
      </svg>
      <span className="pointer-events-none absolute top-0 left-0 font-mono text-[10.5px] text-fg-3 tabular">{top.toFixed(0)} ms</span>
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
  if (report.error) return <p className="mt-3 text-[12.5px] text-warn">{report.error}</p>;
  const grade = report.grade ?? "-";
  const poor = ["C", "D", "F"].includes(grade);
  return (
    <div className="mt-4 flex flex-wrap items-start gap-x-8 gap-y-4 border-t border-line pt-4">
      <div className="flex items-baseline gap-3">
        <span className={clsx("text-[40px] leading-none font-semibold tracking-[-0.03em]", gradeTone[grade] ?? "text-fg")}>{grade}</span>
        <span className="text-[12.5px] text-fg-2">
          {report.addedMs !== null && (
            <>
              <span className="font-mono text-fg tabular">+{report.addedMs.toFixed(0)} ms</span> {t("when busy")}
            </>
          )}
          {report.rpm !== null && <span className="block text-fg-3">{t("{rpm} round trips a minute", { rpm: report.rpm })}</span>}
        </span>
      </div>
      <dl className="flex gap-6">
        {[report.idle, report.download, report.upload].map((phase) => (
          <div key={phase.phase}>
            <dt className="flex items-center gap-1.5 text-[11.5px] text-fg-3">
              <span className="size-1.5 rounded-full" style={{ background: phaseColor[phase.phase] }} aria-hidden />
              {t(phaseName[phase.phase])}
            </dt>
            <dd className="mt-0.5 font-mono text-[13px] text-fg tabular">
              {phase.medianMs !== null ? `${phase.medianMs.toFixed(0)} ms` : "—"}
            </dd>
            {phase.mbps !== null && <dd className="font-mono text-[11.5px] text-fg-3 tabular">{phase.mbps.toFixed(0)} Mbit/s</dd>}
          </div>
        ))}
      </dl>
      <p className="basis-full text-[12.5px] leading-relaxed text-fg-2">
        {poor
          ? t(
              "Latency climbs a lot while the line is busy, so a download or an upload makes games and calls lag. The usual fix is on the router: Turn on Smart Queue Management (often called SQM, Smart QoS, fq_codel, or Cake). Without it, capping speed a little below the line's in the router's QoS settings helps.",
            )
          : grade === "B"
            ? t("Latency rises a little under load. Most calls and games won't notice; competitive games might during big downloads.")
            : t("Latency barely moves when the line is busy: The router manages its queue well.")}
        {route !== "Direct" &&
          " " + t("Measured through {route}, which adds its own tunnel; turn it off to see your line itself.", { route: t(route) })}
      </p>
    </div>
  );
}
