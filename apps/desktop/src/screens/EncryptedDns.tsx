import clsx from "clsx";
import { Lock, LockOpen, RotateCw } from "lucide-react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { Button, SectionLabel } from "../components/ui";
import { t } from "../i18n";
import type { Backend, DohProvider, DohResult, EncryptedDnsState } from "../types";

/**
 * DNS over HTTPS for the whole computer. Netwend writes a configuration profile
 * and opens it; macOS asks the user to install it in System Settings, so the
 * change is always the user's to make, and to undo.
 */
export function EncryptedDns({ backend, warpOn }: { backend: Backend; warpOn: boolean }) {
  const [providers, setProviders] = useState<DohProvider[]>([]);
  const [state, setState] = useState<EncryptedDnsState | null>(null);
  const [results, setResults] = useState<Record<string, DohResult>>({});
  const [testing, setTesting] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function test() {
    setTesting(true);
    try {
      const answers = await backend.testDoh("tedem.dev");
      setResults(Object.fromEntries(answers.map((answer) => [answer.id, answer])));
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setTesting(false);
    }
  }

  useEffect(() => {
    void backend.dohProviders().then(setProviders);
    void backend.encryptedDns().then(setState, (error) => setFailure(errorMessage(error)));
    void test();
  }, []);

  // While a profile waits in System Settings, notice when it is installed.
  useEffect(() => {
    if (!state?.downloaded) return;
    const timer = window.setInterval(() => {
      void backend.encryptedDns().then(setState, () => undefined);
    }, 3000);
    return () => window.clearInterval(timer);
  }, [state?.downloaded]);

  async function act(key: string, action: () => Promise<EncryptedDnsState>) {
    setBusy(key);
    setFailure(null);
    try {
      setState(await action());
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(null);
    }
  }

  const installed = state?.installed ?? null;
  const inUse = providers.find((provider) => provider.id === installed);
  const fastest = Object.values(results)
    .filter((result) => result.ms !== null)
    .sort((a, b) => a.ms! - b.ms!)[0]?.id;

  return (
    <section aria-labelledby="encrypted-label" className="mt-7">
      <SectionLabel
        aside={
          <Button size="sm" variant="ghost" onClick={() => void test()} busy={testing}>
            {!testing && <RotateCw className="size-3" aria-hidden />}
            {testing ? t("Testing") : t("Test again")}
          </Button>
        }
      >
        <span id="encrypted-label">{t("Encrypted DNS")}</span>
      </SectionLabel>

      <div
        className={clsx(
          "mb-2 flex items-center gap-2.5 rounded-lg px-3 py-2.5 text-[12.5px]",
          installed ? "bg-tide/8 text-tide" : "bg-bg-1 text-fg-2 shadow-[inset_0_0_0_1px_var(--color-line)]",
        )}
      >
        {installed ? <Lock className="size-4 shrink-0" aria-hidden /> : <LockOpen className="size-4 shrink-0 text-fg-3" aria-hidden />}
        <span className="flex-1">
          {installed
            ? t("On. This computer's lookups go to {provider} over HTTPS, where the network can't read or change them.", {
                provider: inUse?.name ?? t("the chosen provider"),
              })
            : state && !state.supported
              ? t(
                  "On Windows 11, set these servers above, then choose DNS over HTTPS in Settings, Network & internet, your connection, DNS server assignment.",
                )
              : t("Off. Lookups travel unencrypted, so the network can read them and answer for them.")}
        </span>
        {installed && (
          <Button size="sm" busy={busy === "remove"} onClick={() => void act("remove", () => backend.removeEncryptedDns())}>
            {t("Turn off")}
          </Button>
        )}
      </div>

      {state?.downloaded && !installed && (
        <div className="mb-2 rounded-lg bg-accent/10 px-3 py-2.5 text-[12.5px] text-fg-2 shadow-[inset_0_0_0_1px_rgb(139_157_255/0.3)]">
          <p className="text-fg">{t("One step left in System Settings.")}</p>
          <p className="mt-0.5">
            {t(
              "Open General, then Device Management, double-click the Netwend profile, and choose Install. Netwend notices when it's done.",
            )}
          </p>
        </div>
      )}

      <ul className="overflow-hidden rounded-lg bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] [&>li+li]:border-t [&>li+li]:border-line">
        {providers.map((provider) => {
          const result = results[provider.id];
          const current = installed === provider.id;
          return (
            <li key={provider.id} className="flex min-h-12 items-center gap-3 px-3 py-2">
              <span
                className={clsx("size-1.5 shrink-0 rounded-full", current ? "bg-tide shadow-[0_0_8px_var(--color-tide)]" : "bg-fg-3/40")}
                aria-hidden
              />
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline gap-2">
                  <span className="text-[13px] text-fg">{provider.name}</span>
                  {fastest === provider.id && <span className="text-[11px] text-ok">{t("Fastest here")}</span>}
                </span>
                <span className="block truncate text-[12px] text-fg-3">{t(provider.note)}</span>
              </span>
              <span className="w-36 shrink-0 text-right text-[12px]">
                {!result ? (
                  testing ? (
                    <span className="inline-block h-2 w-16 animate-pulse rounded bg-bg-3" />
                  ) : null
                ) : result.ms !== null ? (
                  <span className="font-mono text-fg-2 tabular">{result.ms.toFixed(0)} ms</span>
                ) : (
                  <span className="text-warn">{result.error ? t(result.error) : t("Unreachable")}</span>
                )}
              </span>
              {state?.supported && (
                <Button
                  size="sm"
                  variant={current ? "ghost" : "secondary"}
                  disabled={current || busy !== null || (result !== undefined && result.ms === null)}
                  busy={busy === provider.id}
                  onClick={() => void act(provider.id, () => backend.installEncryptedDns(provider.id))}
                  className="w-16"
                >
                  {current ? t("In use") : t("Use")}
                </Button>
              )}
            </li>
          );
        })}
      </ul>

      {failure && <p className="selectable mt-2 font-mono text-[12px] text-bad">{failure}</p>}

      <p className="mt-2 text-[11.5px] leading-relaxed text-fg-3">
        {t(
          "Each provider is asked for tedem.dev over HTTPS; the time includes setting up the secure connection, which happens once and is then reused. A provider marked unreachable is likely blocked on this network.",
        )}
        {warpOn &&
          ` ${t("While WARP is connected it answers lookups itself, already encrypted; the profile matters when WARP is off.")}`}
      </p>
    </section>
  );
}
