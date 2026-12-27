import clsx from "clsx";
import { DoorOpen, Plus, X } from "lucide-react";
import { useState, type FormEvent } from "react";
import { errorMessage } from "../../api";
import { ms } from "../../format";
import { fromBackend, t } from "../../i18n";
import { useKept } from "../../kept";
import type { Backend, PortResult } from "../../types";
import { RunButton, TestRow } from "./TestRow";

/** Ports people ask about. */
const KNOWN_PORTS = [22, 53, 80, 443, 853, 3389, 5900, 25565, 27015];

/** What usually listens on a port, when it is one people ask about. */
function portName(port: number): string | null {
  switch (port) {
    case 443:
      return "HTTPS";
    case 80:
      return "HTTP";
    case 22:
      return "SSH";
    case 53:
      return t("DNS over TCP");
    case 853:
      return t("DNS over TLS");
    case 3389:
      return t("Remote Desktop");
    case 5900:
      return t("Screen Sharing");
    case 25565:
      return "Minecraft";
    case 27015:
      return t("Steam games");
    default:
      return null;
  }
}

/** Which of the chosen ports the host answers on. */
export function PortsTest({ backend, host }: { backend: Backend; host: string }) {
  const [ports, setPorts] = useKept<number[]>("ports.chosen", [80, 443]);
  const [extra, setExtra] = useState("");
  const [results, setResults] = useKept<PortResult[] | null>("ports.results", null);
  const [checkedHost, setCheckedHost] = useKept("ports.checkedHost", "");
  const [checking, setChecking] = useKept("ports.checking", false);
  const [failure, setFailure] = useKept<string | null>("ports.failure", null);

  const toggle = (port: number) =>
    setPorts((current) => (current.includes(port) ? current.filter((item) => item !== port) : [...current, port].sort((a, b) => a - b)));

  function addExtra(event: FormEvent) {
    event.preventDefault();
    const port = Number(extra);
    if (!Number.isInteger(port) || port < 1 || port > 65535) return;
    setPorts((current) => (current.includes(port) ? current : [...current, port].sort((a, b) => a - b)));
    setExtra("");
  }

  async function check() {
    setChecking(true);
    setFailure(null);
    try {
      setResults(await backend.checkPorts(host, ports));
      setCheckedHost(host);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setChecking(false);
    }
  }

  const choices = [...new Set([...KNOWN_PORTS, ...ports])].sort((a, b) => a - b);
  const extraValid = /^\d{1,5}$/.test(extra) && Number(extra) >= 1 && Number(extra) <= 65535;

  return (
    <TestRow
      icon={DoorOpen}
      title={t("Open ports")}
      hint={t(
        "Opens a TCP connection to each port and closes it at once. \"No answer\" usually means a firewall drops the attempt; UDP ports, which voice and many games use, can't be checked this way.",
      )}
      ran={results && checkedHost}
      action={<RunButton busy={checking} disabled={!host || ports.length === 0} label={t("Check")} onClick={() => void check()} />}
    >
      <div className="mt-2.5 flex flex-wrap items-center gap-1.5 pl-7">
        {choices.map((port) => {
          const on = ports.includes(port);
          return (
            <button
              key={port}
              type="button"
              aria-pressed={on}
              onClick={() => toggle(port)}
              className={clsx(
                "flex h-6 items-center gap-1.5 rounded-md px-2 text-[0.71875rem] transition-colors",
                on
                  ? "bg-accent/14 text-fg shadow-[inset_0_0_0_1px_var(--color-focus)]"
                  : "bg-bg-0 text-fg-2 shadow-[inset_0_0_0_1px_var(--color-line)] hover:text-fg",
              )}
            >
              <span className="font-mono tabular">{port}</span>
              {portName(port) && <span className={on ? "text-fg-2" : "text-fg-3"}>{portName(port)}</span>}
              {on && !portName(port) && <X className="size-3" aria-label={t("Remove")} />}
            </button>
          );
        })}
        <form onSubmit={addExtra} className="flex items-center">
          <input
            value={extra}
            onChange={(event) => setExtra(event.target.value.replace(/\D/g, "").slice(0, 5))}
            placeholder={t("Port")}
            aria-label={t("Another port")}
            inputMode="numeric"
            className="h-6 w-32 rounded-l-md bg-bg-0 px-2 font-mono text-[0.71875rem] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_var(--color-focus)]"
          />
          <button
            type="submit"
            disabled={!extraValid}
            aria-label={t("Add port")}
            className="grid h-6 w-6 place-items-center rounded-r-md bg-bg-2 text-fg-3 shadow-[inset_0_0_0_1px_var(--color-line)] hover:text-fg disabled:opacity-50"
          >
            <Plus className="size-3" aria-hidden />
          </button>
        </form>
      </div>

      {failure && (
        <p role="alert" className="selectable mt-3 pl-7 text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}

      {results && (
        <ul aria-label={t("Ports on {host}", { host: checkedHost })} className="mt-3 ml-7 overflow-hidden rounded-lg bg-bg-0 shadow-[inset_0_0_0_1px_var(--color-line)]">
          {results.map((result) => (
            <li key={result.port} className="flex h-9 items-center gap-3 border-b border-line px-4 last:border-b-0">
              <span
                className={clsx("size-1.5 rounded-full", result.open ? "bg-ok shadow-[0_0_8px_var(--color-ok)]" : "bg-fg-3/50")}
                aria-hidden
              />
              <span className="selectable w-14 font-mono text-[0.78125rem] text-fg tabular">{result.port}</span>
              <span className="flex-1 text-[0.78125rem] text-fg-3">{portName(result.port) ?? ""}</span>
              <span className={clsx("text-[0.78125rem]", result.open ? "text-ok" : "text-fg-3")}>
                {result.open ? t("Open") : result.error === "No answer in time" ? t("No answer") : t("Closed")}
              </span>
              <span className="selectable w-16 text-right font-mono text-[0.75rem] text-fg-2 tabular">
                {result.ms !== null ? ms(result.ms) : "—"}
              </span>
            </li>
          ))}
        </ul>
      )}
    </TestRow>
  );
}
