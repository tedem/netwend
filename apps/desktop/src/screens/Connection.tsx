import { AppWindow, Cloud, Laptop, Split, Waypoints } from "lucide-react";
import { useState } from "react";
import { Notice } from "../components/Notice";
import {
  advise,
  appsProfile,
  choiceOf,
  lastChoice,
  methodsOf,
  obstacle,
  rememberChoice,
  sameChoice,
  settle,
  type Choice,
  type Method,
  type Scope,
} from "../connection";
import { activeProfile, enabledApps, nameList, tunnelExit } from "../describe";
import type { History } from "../hooks/useConnectionCheck";
import { t } from "../i18n";
import type { Status } from "../status";
import type { Backend, ConnectionCheck, Snapshot } from "../types";
import { AppsDialog } from "./connection/AppsDialog";
import { Header } from "./connection/Header";
import { Question, type Answer } from "./connection/Question";
import { Reach } from "./connection/Reach";

/** The first screen: whether Netwend is on, what it connects, and how. */
export function Connection({
  snapshot,
  backend,
  check,
  history,
  checking,
  status,
  warnings,
  sites,
  pending,
  onSnapshot,
  onSites,
  onCheck,
  onConnect,
  onStop,
  onOpenApps,
}: {
  snapshot: Snapshot;
  backend: Backend;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  status: Status;
  /** What the last start or stop couldn't put back by itself. */
  warnings: string[];
  /** Null until the settings are read, so adding one can't replace the kept list. */
  sites: string[] | null;
  pending: boolean;
  onSnapshot(snapshot: Snapshot): void;
  onSites(sites: string[]): void;
  onCheck(): void;
  /** `from` is the snapshot to judge the choice by, when it has just changed. */
  onConnect(choice: Choice, from?: Snapshot): void;
  onStop(): void;
  onOpenApps(): void;
}) {
  const running = activeProfile(snapshot);
  const live = choiceOf(snapshot, running);
  const [picking, setPicking] = useState<{ connectAfter: boolean } | null>(null);

  // The answers follow what runs whenever that changes. With nothing on,
  // they are the ones given last.
  const [picked, setPicked] = useState<Choice>(() => live ?? lastChoice(snapshot));
  const [seen, setSeen] = useState(running?.name);
  if (running?.name !== seen) {
    setSeen(running?.name);
    if (live) setPicked(live);
  }
  const choice = settle(snapshot, picked);
  const choose = (change: Partial<Choice>) => {
    const next = settle(snapshot, { ...choice, ...change });
    rememberChoice(next);
    setPicked(next);
  };

  const apps = appsProfile(snapshot);
  const names = enabledApps(apps);

  function connect() {
    if (choice.scope === "apps" && names.length === 0) setPicking({ connectAfter: true });
    else onConnect(choice);
  }

  async function saveApps(paths: string[]) {
    const next = await backend.setApps(paths);
    onSnapshot(next);
    const connectAfter = picking?.connectAfter;
    setPicking(null);
    if (connectAfter) onConnect(choice, next);
  }

  const scopes: Answer<Scope>[] = [
    { value: "all", label: t("Whole computer"), icon: Laptop, hint: t("Browsers and apps") },
    { value: "apps", label: t("Chosen apps"), icon: AppWindow, hint: names.length ? nameList(names) : t("Only the ones you choose") },
  ];
  const words: Record<Method, Omit<Answer<Method>, "value" | "disabled">> = {
    "no-tunnel": {
      label: t("No tunnel"),
      badge: t("Recommended"),
      icon: Split,
      hint: t("Connects directly and gets past blocks. Your IP address doesn't change."),
    },
    tunnel: { label: t("Netwend Tunnel"), icon: Waypoints, hint: t("Goes out through {exit}, for blocks the first one can't get past.", { exit: tunnelExit(snapshot) }) },
    warp: { label: t("WARP app"), icon: Cloud, hint: t("Carries all traffic, voice included.") },
  };
  const methods = methodsOf(snapshot).map((method): Answer<Method> => {
    const reason = obstacle(snapshot, { scope: choice.scope, method });
    // The WARP app is a proxy for chosen apps, so their voice stays outside it.
    const hint = method === "warp" && choice.scope === "apps" ? t("The apps go out through Cloudflare's WARP app.") : words[method].hint;
    return { ...words[method], value: method, hint: reason ?? hint, disabled: reason !== null };
  });

  const advice = pending ? null : advise(snapshot, check, running);

  return (
    <div className="flex min-h-full flex-col gap-5 px-6 pt-4 pb-6">
      <Header
        status={status}
        checking={checking}
        running={running !== undefined}
        chosen={sameChoice(live, choice)}
        blocked={obstacle(snapshot, choice) !== null}
        pending={pending}
        onConnect={connect}
        onStop={onStop}
        onOpenApps={running?.mode === "application" ? onOpenApps : undefined}
        onCheck={onCheck}
      />
      <Notice messages={warnings} />
      <Question
        label={t("What to connect")}
        answers={scopes}
        value={choice.scope}
        live={live?.scope}
        onChange={(scope) => choose({ scope })}
        aside={
          choice.scope === "apps" && (
            <button type="button" onClick={() => setPicking({ connectAfter: false })} className="rounded-sm text-[0.75rem] text-accent hover:underline">
              {names.length ? t("Change apps") : t("Choose apps")}
            </button>
          )
        }
      />
      <Question label={t("How to connect")} answers={methods} value={choice.method} live={live?.method} onChange={(method) => choose({ method })} />
      <Reach
        check={check}
        history={history}
        checking={checking}
        sites={sites}
        advice={advice}
        onSites={onSites}
        onTunnel={advice?.tunnel && choice.method !== "tunnel" ? () => choose({ method: "tunnel" }) : undefined}
      />
      <AppsDialog
        backend={backend}
        open={picking !== null}
        chosen={apps?.apps.map((app) => app.executable) ?? []}
        running={live?.scope === "apps"}
        onClose={() => setPicking(null)}
        onSave={saveApps}
      />
    </div>
  );
}
