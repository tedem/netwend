import { PackageOpen } from "lucide-react";
import { motion } from "motion/react";
import { errorMessage } from "../../api";
import { num } from "../../format";
import { fromBackend, t } from "../../i18n";
import { useKept } from "../../kept";
import { rich } from "../../rich";
import type { Backend, MtuReport, NetworkReport } from "../../types";
import { RunButton, TestRow } from "./TestRow";

/** The scale the MTU meter draws, in bytes. */
const MTU_FLOOR = 1200;
const MTU_CEILING = 1500;

/** The largest packet that reaches the host in one piece. */
export function PacketTest({ backend, host }: { backend: Backend; host: string }) {
  // What This connection read, once it was open: whether a tunnel carries the internet.
  const [network] = useKept<NetworkReport | null>("network.report", null);
  const tunnelMtu = network?.network.tunnels.find((tunnel) => tunnel.name === network.network.internetVia)?.mtu ?? null;
  const [report, setReport] = useKept<MtuReport | null>("mtu.report", null);
  const [measuring, setMeasuring] = useKept("mtu.measuring", false);

  async function measure() {
    setMeasuring(true);
    setReport(null);
    try {
      setReport(await backend.pathMtu(host));
    } catch (error) {
      setReport({ host, mtu: null, error: errorMessage(error) });
    } finally {
      setMeasuring(false);
    }
  }

  const mtu = report?.mtu ?? null;
  const share = mtu === null ? 0 : Math.min(1, Math.max(0.02, (mtu - MTU_FLOOR) / (MTU_CEILING - MTU_FLOOR)));
  let verdict: string | null = null;
  if (mtu !== null) {
    if (mtu >= 1500) verdict = t("Full-size packets get through, as on an ordinary connection.");
    else if (tunnelMtu !== null && mtu <= tunnelMtu)
      verdict = t("The tunnel sets this: It wraps each packet in its own, so it carries {mtu} bytes at most. That's expected and nothing to fix.", { mtu });
    else
      verdict = t(
        "Something on the way only carries {mtu} bytes. Larger packets are split or dropped, which some sites and games handle badly. Usually a VPN, a PPPoE line (1492), or a mobile network is the cause.",
        { mtu },
      );
  }

  return (
    <TestRow
      icon={PackageOpen}
      title={t("Largest packet")}
      hint={t(
        "Pings with \"don't fragment\" set, halving the gap between sizes that pass and sizes that don't. It takes about ten pings and needs a host that answers ping.",
      )}
      ran={report?.host}
      action={<RunButton busy={measuring} disabled={!host} label={t("Measure")} onClick={() => void measure()} />}
    >
      {report && (
      <motion.div
        initial={{ opacity: 0, y: -4 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.2 }}
        className="mt-3 pl-7"
      >
        {mtu === null ? (
          <p role="alert" className="selectable text-[0.78125rem] text-warn">
            {report.error ? fromBackend(report.error) : t("No answer")}
          </p>
        ) : (
          <>
            <p className="selectable text-[0.78125rem] text-fg-3" role="status">
              {rich("{size} bytes reach {host} in one piece", {
                size: <span className="mr-1 font-mono text-[1.375rem] leading-7 text-fg tabular">{mtu}</span>,
                host: report.host,
              })}
            </p>
            <div className="relative mt-3 h-1.5 rounded-full bg-bg-3" aria-hidden>
              <motion.span
                className="absolute inset-y-0 left-0 rounded-full bg-gradient-to-r from-tide to-accent"
                initial={{ width: 0 }}
                animate={{ width: `${share * 100}%` }}
                transition={{ type: "spring", stiffness: 180, damping: 28 }}
              />
            </div>
            <div className="mt-1 flex justify-between font-mono text-[0.65625rem] text-fg-3 tabular" aria-hidden>
              <span>{num(MTU_FLOOR)}</span>
              <span>{num(MTU_CEILING)}</span>
            </div>
            <p className="mt-2 text-[0.78125rem] leading-relaxed text-fg-2">{verdict}</p>
          </>
        )}
      </motion.div>
      )}
    </TestRow>
  );
}
