import { AppWindow, ArrowLeftRight, Cloud, EyeOff, Laptop, Lightbulb, Power, RotateCw, SlidersHorizontal, Split, Stethoscope, Waypoints, X } from "lucide-react";
import { useRef, useState } from "react";
import { AppIcon } from "../components/AppIcon";
import { Notice } from "../components/Notice";
import type { Place, Screen } from "../components/TopBar";
import { Button, IconButton, Page, Tooltip } from "../components/ui";
import {
  advise,
  appsProfile,
  choiceOf,
  methodsOf,
  obstacle,
  sameChoice,
  type Choice,
  type Method,
  type Scope,
} from "../connection";
import { activeProfile, enabledApps, nameList, tunnelExit } from "../describe";
import { ms } from "../format";
import type { Elsewhere } from "../hooks/useAppLauncher";
import { HISTORY, type History } from "../hooks/useConnectionCheck";
import { t } from "../i18n";
import { usePulse } from "../pulse";
import type { Status } from "../status";
import type { Backend, ConnectionCheck, Snapshot } from "../types";
import { AppsDialog } from "./connection/AppsDialog";
import { Launcher } from "./connection/Launcher";
import { Reading } from "./connection/Line";
import { Picker, type Answer } from "./connection/Picker";
import { PowerButton } from "./connection/PowerButton";
import { Details, Sites } from "./connection/Sites";

/** As many app icons as stand in one line of a menu. */
const MOST_ICONS = 6;

/** The first screen: one button that connects, what connects and how, and whether the user's sites answer. */
export function Connection({
  snapshot,
  choice,
  choose,
  backend,
  check,
  history,
  checking,
  status,
  warnings,
  failure,
  onPutBack,
  sites,
  pending,
  onSnapshot,
  onSites,
  onCheck,
  onConnect,
  onStop,
  elsewhere,
  onOpenApp,
  onLeave,
  onGo,
  onCheckup,
}: {
  snapshot: Snapshot;
  /** What connects next, and how. */
  choice: Choice;
  choose(change: Partial<Choice>): void;
  backend: Backend;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  status: Status;
  /** What the last start or stop couldn't put back by itself. */
  warnings: string[];
  /** Why the last start or stop didn't work. */
  failure: string | null;
  /** Tries again to put back the settings of a route that is gone. */
  onPutBack(): void;
  /** Null until the settings are read, so adding one can't replace the kept list. */
  sites: string[] | null;
  pending: boolean;
  onSnapshot(snapshot: Snapshot): void;
  onSites(sites: string[]): void;
  onCheck(): void;
  /** `from` is the snapshot to judge the choice by, when it has just changed. */
  onConnect(choice: Choice, from?: Snapshot): void;
  onStop(): void;
  /** A chosen app that is open, but not through Netwend. */
  elsewhere: Elsewhere | null;
  /** Opens the chosen app at `executable` through the route; with `restart`, one open some other way is quit first. */
  onOpenApp(executable: string, restart?: boolean): Promise<unknown>;
  /** Leaves the app `elsewhere` as it is. */
  onLeave(): void;
  /** Opens another screen, on a part of it or a host where one is given. */
  onGo(screen: Screen, place?: Place): void;
  /** Looks for what makes the internet slow. */
  onCheckup(): void;
}) {
  const running = activeProfile(snapshot);
  const live = choiceOf(snapshot, running);
  /** Whether the numbers behind the time are open. */
  const [asking, setAsking] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const reading = useRef<HTMLButtonElement>(null);
  const [picking, setPicking] = useState<{ connectAfter: boolean } | null>(null);

  const apps = appsProfile(snapshot);
  const names = enabledApps(apps);

  // Connecting opens a single chosen app. Of more, the user opens the ones they want.
  const toOpen = running?.mode === "application" ? running.apps.filter((app) => app.enabled) : [];

  function connect() {
    if (choice.scope === "apps" && names.length === 0) setPicking({ connectAfter: true });
    else onConnect(choice);
  }

  async function restart(app: Elsewhere) {
    setRestarting(true);
    await onOpenApp(app.executable, true);
    setRestarting(false);
  }

  async function saveApps(paths: string[]) {
    const next = await backend.setApps(paths);
    onSnapshot(next);
    const connectAfter = picking?.connectAfter;
    setPicking(null);
    if (connectAfter) onConnect(choice, next);
  }

  const chosenApps = apps?.apps.filter((app) => app.enabled) ?? [];
  const icons = chosenApps.length > 0 && (
    <span aria-hidden className="mt-2 flex items-center gap-1.5">
      {chosenApps.slice(0, MOST_ICONS).map((app) => (
        <AppIcon key={app.executable} backend={backend} name={app.name} path={app.executable} className="size-6" />
      ))}
      {chosenApps.length > MOST_ICONS && <span className="text-[0.75rem] font-medium text-fg-2 tabular">+{chosenApps.length - MOST_ICONS}</span>}
    </span>
  );
  const scopes: Answer<Scope>[] = [
    { value: "all", label: t("Whole computer"), icon: Laptop, hint: t("Browsers and apps") },
    { value: "apps", label: t("Chosen apps"), icon: AppWindow, hint: names.length ? nameList(names) : t("Only the ones you choose"), parts: icons },
  ];
  const words: Record<Method, Omit<Answer<Method>, "value" | "disabled">> = {
    "no-tunnel": {
      label: t("No tunnel"),
      badge: t("Recommended"),
      icon: Split,
      hint: t("Connects directly and gets past blocks. Your IP address doesn't change."),
    },
    tunnel: { label: t("Netwend Tunnel"), icon: Waypoints, hint: t("Goes out through {exit}, for blocks the first one can't get past.", { exit: tunnelExit(snapshot) }) },
    tor: {
      label: "Tor",
      icon: EyeOff,
      hint: t("Hides your IP address: Sites see a Tor server's instead. Slower, and voice doesn't go through it. The first connection can take a minute."),
    },
    warp: { label: t("WARP app"), icon: Cloud, hint: t("Carries all traffic, voice included.") },
  };
  const methods = methodsOf(snapshot).map((method): Answer<Method> => {
    const reason = obstacle(snapshot, { scope: choice.scope, method });
    // The WARP app is a proxy for chosen apps, so their voice stays outside it.
    const hint = method === "warp" && choice.scope === "apps" ? t("The apps go out through Cloudflare's WARP app.") : words[method].hint;
    return { ...words[method], value: method, hint: reason ?? hint, disabled: reason !== null };
  });

  const advice = pending ? null : advise(snapshot, check, running);

  const chosen = sameChoice(live, choice);
  const blocked = obstacle(snapshot, choice);
  const on = running !== undefined;
  const pulse = usePulse(backend, running ? `${running.name} ${running.route}` : null, pending);
  const latest = on && !pending ? pulse.netwend.at(-1) : undefined;
  const way = words[live?.method ?? "no-tunnel"];
  const checks = { check, history, checking: checking || pending, onCheck, onTest: (host: string) => onGo("Tests", { tab: "site", host }) };
  const switchable = !pending && on && (!chosen || status.retry);

  return (
    <Page title={t("Connection")}>
      <div className="flex flex-1 flex-col items-center text-center" style={{ paddingTop: "max(12px, calc(50vh - 270px))" }}>
        <PowerButton
          on={on && !pending}
          works={status.phase === "connected"}
          busy={pending}
          pulse={pulse}
          far={live?.method === "tor"}
          disabled={!on && blocked !== null}
          label={on ? t("Disconnect") : t("Connect")}
          onPress={on ? onStop : connect}
          route={
            latest && (
              <Tooltip text={way.label}>
                <button
                  ref={reading}
                  type="button"
                  aria-haspopup="dialog"
                  aria-expanded={asking}
                  onClick={() => setAsking(!asking)}
                  className="flex h-8 items-center rounded-full px-3 transition-colors hover:bg-fill"
                >
                  <Reading icon={way.icon} label={way.label} ms={latest.ms} />
                </button>
              </Tooltip>
            )
          }
        />
        <Details open={asking && latest !== undefined} anchor={reading} name="Internet" onClose={() => setAsking(false)} {...checks} history={{ Internet: pulse.netwend.slice(-HISTORY) }} />

        <div className="mt-9 short:mt-6" role="status">
          <h2 className="text-[2.5rem] leading-[1.1] font-semibold tracking-[-0.01em]">{status.title}</h2>
          <p className="mx-auto mt-2 max-w-[56ch] text-[1.0625rem] leading-6 text-fg-3">
            {status.phase === "idle" ? t("Your internet works as usual. Press the button to connect.") : status.phase === "connected" && live?.method !== "tor" ? t("Press the button to disconnect") : status.detail}
          </p>
        </div>

        <div className="mt-7 flex flex-wrap justify-center gap-2 short:mt-4">
          <Picker label={t("How to connect")} answers={methods} value={choice.method} live={live?.method} reading={latest && latest.ms !== null ? ms(latest.ms) : undefined} disabled={pending} onChange={(method) => choose({ method })} />
          <Picker
            label={t("What to connect")}
            answers={scopes}
            value={choice.scope}
            live={live?.scope}
            disabled={pending}
            onChange={(scope) => {
              choose({ scope });
              // Without an app there is nothing to connect yet: Ask which.
              if (scope === "apps" && names.length === 0) setPicking({ connectAfter: false });
            }}
            extra={{ label: names.length ? t("Change apps") : t("Choose apps"), icon: SlidersHorizontal, run: () => setPicking({ connectAfter: false }) }}
          />
          {switchable && (
            <Button size="lg" variant="primary" disabled={blocked !== null} onClick={connect}>
              {chosen ? <Power className="size-4" aria-hidden /> : <ArrowLeftRight className="size-4" aria-hidden />}
              {chosen ? t("Connect again") : t("Switch to this")}
            </Button>
          )}
          {toOpen.length > 0 && <Launcher backend={backend} apps={toOpen} disabled={pending} onOpen={(executable) => void onOpenApp(executable)} onChange={() => setPicking({ connectAfter: false })} />}
        </div>

        <button
          type="button"
          onClick={onCheckup}
          className="mt-[18px] inline-flex h-9 items-center gap-2 rounded-full bg-accent/10 pr-4 pl-[13px] text-[0.875rem] font-medium text-accent transition-colors hover:bg-accent/16 short:mt-3"
        >
          <Stethoscope className="size-4" strokeWidth={1.9} aria-hidden />
          {t("Why is my internet slow?")}
        </button>

        {failure && !pending && (
          <div className="mt-5 w-full max-w-[560px] text-left">
            <Notice title={t("That didn't work")} messages={[failure]} />
          </div>
        )}
        {snapshot.leftOver && !pending && (
          <div className="mt-5 w-full max-w-[560px] text-left">
            <Notice title={t("The settings of the last route are still in place")} messages={[snapshot.leftOver]}>
              <Button size="sm" onClick={onPutBack}>
                {t("Put them back")}
              </Button>
            </Notice>
          </div>
        )}
        {warnings.length > 0 && (
          <div className="mt-5 w-full max-w-[560px] text-left">
            <Notice messages={warnings} />
          </div>
        )}
        {elsewhere && !pending && (
          <div role="status" className="lifted mt-5 flex max-w-[560px] items-center gap-3 rounded-2xl py-2.5 pr-2.5 pl-3 text-left">
            <AppIcon backend={backend} name={elsewhere.name} path={elsewhere.executable} className="size-9" />
            <div className="min-w-0 flex-1">
              <p className="text-[0.8125rem] font-medium">{t("{name} is open without Netwend", { name: elsewhere.name })}</p>
              <p className="mt-0.5 text-[0.75rem] text-fg-2">{t("Restart it so its connections go through Netwend.")}</p>
            </div>
            <Button size="sm" variant="primary" disabled={restarting} onClick={() => void restart(elsewhere)}>
              <RotateCw className={restarting ? "size-3 animate-spin" : "size-3"} aria-hidden />
              {t("Restart")}
            </Button>
            <IconButton label={t("Close")} disabled={restarting} onClick={onLeave}>
              <X className="size-4" aria-hidden />
            </IconButton>
          </div>
        )}
        {advice && !elsewhere && (
          <div role="status" className="mt-5 flex max-w-[600px] flex-wrap items-center justify-center gap-x-3 gap-y-2 text-left text-[0.8125rem] text-fg-2">
            <Lightbulb className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} aria-hidden />
            <span className="min-w-40 flex-1">{advice.text}</span>
            {advice.tunnel && choice.method !== "tunnel" && (
              <Button size="sm" onClick={() => choose({ method: "tunnel" })}>
                {t("Choose Netwend Tunnel")}
              </Button>
            )}
          </div>
        )}

        <div className="mt-auto pt-6 short:pt-4">
          <Sites sites={sites} onSites={onSites} {...checks} />
        </div>
      </div>
      <AppsDialog
        backend={backend}
        open={picking !== null}
        chosen={apps?.apps.map((app) => app.executable) ?? []}
        running={live?.scope === "apps"}
        onClose={() => setPicking(null)}
        onSave={saveApps}
      />
    </Page>
  );
}
