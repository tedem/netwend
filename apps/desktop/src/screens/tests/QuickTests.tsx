import clsx from "clsx";
import { Gauge, Search, type LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { errorMessage } from "../../api";
import { CopyButton, Mono, Tooltip } from "../../components/ui";
import { ms } from "../../format";
import { fromBackend, t } from "../../i18n";
import { useKept } from "../../kept";
import { rich } from "../../rich";
import type { Backend, DnsReport, LatencyReport } from "../../types";
import { RunButton, TestRow } from "./TestRow";

export function LatencyTest({ backend, host }: { backend: Backend; host: string }) {
  return (
    <QuickTest
      id="latency"
      icon={Gauge}
      title={t("Connection time")}
      hint={t("Opens a TCP connection to port 443 five times and times each. This is setup time, not ping.")}
      action={t("Test")}
      host={host}
      run={(target) => backend.testLatency(target)}
      render={(report) => <LatencyResult report={report} />}
    />
  );
}

export function LookupTest({ backend, host }: { backend: Backend; host: string }) {
  return (
    <QuickTest
      id="lookup"
      icon={Search}
      title={t("DNS lookup")}
      hint={t("Asks this computer's resolver. A cached answer comes back fast; it shows that the name resolves.")}
      action={t("Look up")}
      host={host}
      run={(target) => backend.lookupDns(target)}
      render={(report) => <DnsResult report={report} />}
    />
  );
}

/** A test that answers in one go. What it found stays while the app is open, under `id`. */
function QuickTest<Report extends { host: string }>({
  id,
  icon,
  title,
  hint,
  action,
  host,
  run,
  render,
}: {
  id: string;
  icon: LucideIcon;
  title: string;
  hint: string;
  action: string;
  host: string;
  run(host: string): Promise<Report>;
  render(report: Report): ReactNode;
}) {
  const [busy, setBusy] = useKept(`tool.${id}.busy`, false);
  const [report, setReport] = useKept<Report | null>(`tool.${id}.report`, null);
  const [failure, setFailure] = useKept<string | null>(`tool.${id}.failure`, null);

  async function start() {
    setBusy(true);
    setFailure(null);
    try {
      setReport(await run(host));
    } catch (error) {
      setReport(null);
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <TestRow
      icon={icon}
      title={title}
      hint={hint}
      ran={report?.host}
      action={<RunButton busy={busy} disabled={!host} label={action} onClick={() => void start()} />}
    >
      <div aria-live="polite" className="pl-7 empty:hidden">
        {failure && <p className="selectable mt-3 text-[0.75rem] text-bad">{fromBackend(failure)}</p>}
        {report && <div className="mt-3">{render(report)}</div>}
      </div>
    </TestRow>
  );
}

function LatencyResult({ report }: { report: LatencyReport }) {
  if (!report.address) {
    return (
      <p className="selectable text-[0.75rem] text-bad">
        {t("Couldn't find {host}: {error}", { host: report.host, error: fromBackend(report.error ?? "") })}
      </p>
    );
  }
  if (!report.stats) {
    return (
      <p className="selectable text-[0.75rem] text-bad">
        {t("None of {sent} connections to {host} opened: {error}", {
          sent: report.sent,
          host: report.host,
          error: fromBackend(report.error ?? ""),
        })}
      </p>
    );
  }
  const { stats } = report;
  const slowest = Math.max(...report.samplesMs.map((sample) => sample ?? 0), 1);
  return (
    <div className="flex flex-wrap items-end gap-x-6 gap-y-3">
      <div>
        <p className="selectable font-mono text-[1.375rem] leading-none tracking-[-0.02em] tabular">{ms(stats.avgMs, 1)}</p>
        <p className="mt-1.5 text-[0.71875rem] text-fg-3">
          {rich("average, {connected} of {sent} opened to {address}", {
            connected: report.connected,
            sent: report.sent,
            address: <Mono className="text-[0.71875rem]">{report.address}</Mono>,
          })}
        </p>
      </div>
      <ol className="flex h-10 items-end gap-1" aria-label={t("Each attempt, in order")}>
        {report.samplesMs.map((sample, index) => {
          const text = sample === null ? t("Failed") : ms(sample, 1);
          return (
            <li key={index} className="h-full w-3">
              <Tooltip text={text} className="flex h-full w-full items-end">
                <motion.span
                  className={clsx("block w-full rounded-[2px]", sample === null ? "bg-bad" : "bg-accent/80")}
                  initial={{ height: 0 }}
                  animate={{ height: `${sample === null ? 100 : Math.max(8, (sample / slowest) * 100)}%` }}
                  transition={{ delay: index * 0.04, type: "spring", stiffness: 300, damping: 26 }}
                />
                <span className="sr-only">{text}</span>
              </Tooltip>
            </li>
          );
        })}
      </ol>
      <dl className="selectable grid grid-cols-3 gap-x-4 text-[0.71875rem] whitespace-nowrap">
        {(
          [
            [t("Fastest"), stats.minMs],
            [t("Slowest"), stats.maxMs],
            [t("Jitter"), stats.jitterMs],
          ] as const
        ).map(([term, value]) => (
          <div key={term}>
            <dt className="text-fg-3">{term}</dt>
            <dd className="font-mono text-fg-2 tabular">{ms(value, 1)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function DnsResult({ report }: { report: DnsReport }) {
  if (report.error) {
    return (
      <p className="selectable text-[0.75rem] text-bad">
        {t("Couldn't find {host}: {error}", { host: report.host, error: fromBackend(report.error) })}
      </p>
    );
  }
  return (
    <div>
      <p className="text-[0.71875rem] text-fg-3">
        {rich(report.addresses.length === 1 ? "{count} address in {time}" : "{count} addresses in {time}", {
          count: report.addresses.length,
          time: <span className="font-mono tabular">{ms(report.elapsedMs, 1)}</span>,
        })}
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
