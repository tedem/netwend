import clsx from "clsx";
import { Lock, LockOpen, RotateCw } from "lucide-react";
import { useEffect, useState } from "react";
import { Failure } from "../../components/Failure";
import { errorMessage } from "../../api";
import { Button, SectionLabel } from "../../components/ui";
import { ms } from "../../format";
import { fromBackend, t } from "../../i18n";
import { useKept } from "../../kept";
import { platform } from "../../platform";
import type { Backend, DohProvider, DohResult, EncryptedDnsState } from "../../types";

/** The name every provider is asked for: a large, neutral site. */
const TEST_NAME = "www.wikipedia.org";

/** A provider whose servers were just set, and whether over HTTPS; a new object each time. */
export interface Chosen {
  id: string;
  encrypt: boolean;
}

/**
 * DNS over HTTPS for the whole computer. Netwend writes a configuration profile
 * and opens it; macOS asks the user to install it in System Settings, so the
 * change is always the user's to make, and to undo. Choosing a provider's
 * servers above over HTTPS opens its profile too, and choosing them without
 * removes an installed one, which would answer in their place. Windows 11
 * needs none: There, HTTPS comes with the servers.
 */
export function EncryptedDns({
  backend,
  warpOn,
  state,
  setState,
  chosen,
}: {
  backend: Backend;
  warpOn: boolean;
  state: EncryptedDnsState | null;
  setState(state: EncryptedDnsState): void;
  chosen: Chosen | null;
}) {
  const [providers, setProviders] = useState<DohProvider[]>([]);
  const [results, setResults] = useKept<Record<string, DohResult> | null>("doh.results", null);
  const [testing, setTesting] = useKept("doh.testing", false);
  const [busy, setBusy] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function test() {
    setTesting(true);
    try {
      const answers = await backend.testDoh(TEST_NAME);
      setResults(Object.fromEntries(answers.map((answer) => [answer.id, answer])));
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setTesting(false);
    }
  }

  useEffect(() => {
    void backend.dohProviders().then(setProviders, (error) => setFailure(errorMessage(error)));
    void backend.encryptedDns().then(setState, (error) => setFailure(errorMessage(error)));
    // The first time only: What was measured stays while the app is open.
    if (!results && !testing) void test();
  }, []);

  useEffect(() => {
    if (!chosen || platform() !== "macos") return;
    if (!chosen.encrypt) {
      // One that isn't read yet may be installed, and one that waits is no longer asked for.
      if (!state || state.installed || state.downloaded) void act("remove", () => backend.removeEncryptedDns());
      return;
    }
    if (results?.[chosen.id]?.ms === null) {
      // A profile of theirs would leave this network without any answers.
      const provider = providers.find((one) => one.id === chosen.id)?.name ?? chosen.id;
      setFailure(t("{provider} doesn't answer over HTTPS on this network, so encryption wasn't turned on.", { provider }));
      return;
    }
    void act(chosen.id, async () => {
      const now = await backend.encryptedDns();
      return !now.supported || now.installed === chosen.id ? now : backend.installEncryptedDns(chosen.id);
    });
  }, [chosen]);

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
  const fastest = Object.values(results ?? {})
    .filter((result) => result.ms !== null)
    .sort((a, b) => a.ms! - b.ms!)[0]?.id;

  return (
    <section aria-labelledby="encrypted-label" className="mt-9">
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

      {/* On Windows, the state is with the servers above. */}
      {platform() !== "windows" && (
        <div
          className={clsx(
            "mb-3 flex items-center gap-3 rounded-[18px] px-5 py-3.5 text-[0.8125rem]",
            installed ? "bg-accent/10 text-fg" : "bg-fill text-fg-2",
          )}
        >
          {installed ? <Lock className="size-4 shrink-0 text-accent" aria-hidden /> : <LockOpen className="size-4 shrink-0 text-fg-3" aria-hidden />}
          <span className="flex-1">
            {installed
              ? t("On. This computer's lookups go to {provider} over HTTPS, where the network can't read or change them.", {
                  provider: inUse?.name ?? t("the chosen provider"),
                })
              : state && !state.supported
                ? t("Netwend can't turn this on here. The times below still show which providers this network lets through.")
                : t("Off. Lookups travel unencrypted, so the network can read them and answer for them.")}
          </span>
          {installed && (
            <Button size="sm" busy={busy === "remove"} onClick={() => void act("remove", () => backend.removeEncryptedDns())}>
              {t("Turn off")}
            </Button>
          )}
        </div>
      )}

      {state?.downloaded && !installed && (
        <div className="mb-2 rounded-lg bg-accent/10 px-3 py-2.5 text-[0.8125rem] text-fg-2" role="status">
          <p className="text-fg">{t("One step left in System Settings.")}</p>
          <p className="mt-0.5">
            {t(
              "Open General, then Device Management, double-click the Netwend profile, and choose Install. Netwend notices when it's done.",
            )}
          </p>
        </div>
      )}

      <ul className="card overflow-hidden [&>li+li]:border-t [&>li+li]:border-line">
        {providers.map((provider) => {
          const result = results?.[provider.id];
          const current = installed === provider.id;
          return (
            <li key={provider.id} className="flex min-h-13 items-center gap-3 px-5 py-2">
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline gap-2">
                  <span className="text-[0.875rem] text-fg">{provider.name}</span>
                  {fastest === provider.id && <span className="text-[0.75rem] text-ok">{t("Fastest here")}</span>}
                </span>
                <span className="block text-[0.75rem] text-fg-3">{fromBackend(provider.note)}</span>
              </span>
              <span className="w-36 shrink-0 text-right text-[0.75rem]">
                {!result ? (
                  testing ? (
                    <span className="inline-block h-2 w-16 rounded bg-bg-3" />
                  ) : null
                ) : result.ms !== null ? (
                  <span className="selectable text-[0.875rem] text-fg-2 tabular">{ms(result.ms)}</span>
                ) : (
                  <span className="text-warn">{result.error ? fromBackend(result.error) : t("Unreachable")}</span>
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

      {failure && (
        <Failure message={failure} className="mt-2" />
      )}

      <p className="mt-2 text-[0.75rem] leading-relaxed text-fg-3">
        {t(
          "Each provider is asked for {name} over HTTPS; the time includes setting up the secure connection, which happens once and is then reused. A provider marked unreachable is likely blocked on this network.",
          { name: TEST_NAME },
        )}
        {warpOn &&
          ` ${t("While WARP is connected it answers lookups itself, already encrypted; the profile matters when WARP is off.")}`}
      </p>
    </section>
  );
}
