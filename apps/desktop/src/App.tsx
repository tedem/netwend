import clsx from "clsx";
import { Activity, AudioWaveform, Globe, LayoutGrid, Layers, Network as NetworkIcon, Download, RefreshCw, Route as RouteIcon, ScanSearch, Settings2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Toaster, toast } from "sonner";
import { errorMessage, loadBackend } from "./api";
import { Button, Logomark, StatusDot } from "./components/ui";
import { useMonitor } from "./monitor";
import { Diagnostics } from "./screens/Diagnostics";
import { Dns } from "./screens/Dns";
import { Route } from "./screens/Route";
import { Monitor } from "./screens/Monitor";
import { Network } from "./screens/Network";
import { Overview } from "./screens/Overview";
import { Profiles } from "./screens/Profiles";
import { CloseDialog, QuitDialog, Settings } from "./screens/Settings";
import { UpdateDialog } from "./components/UpdateDialog";
import { WarpTermsDialog, needsWarpTerms } from "./components/WarpTermsDialog";
import { appRoute, discordProfile, freeDiscordName } from "./discord";
import { useAppearance } from "./appearance";
import { setLanguage, t, type Language } from "./i18n";
import { activeProfile, phaseColor, status, type Phase } from "./status";
import type { AppSettings, Backend, ConnectionCheck, ReleaseInfo, Snapshot } from "./types";
import { palette } from "./palette";

const screens = [
  { name: "Overview", icon: LayoutGrid, key: "1" },
  { name: "Profiles", icon: Layers, key: "2" },
  { name: "Monitor", icon: AudioWaveform, key: "3" },
  { name: "Network", icon: NetworkIcon, key: "4" },
  { name: "Route", icon: RouteIcon, key: "5" },
  { name: "DNS", icon: Globe, key: "6" },
  { name: "Diagnostics", icon: ScanSearch, key: "7" },
] as const;
const settingsItem = { name: "Settings", icon: Settings2, key: "," } as const;
type Screen = (typeof screens)[number]["name"] | "Settings";

// The CLI can change the engine behind the window's back, so keep checking.
const REFRESH_MS = 4000;
// Real requests cost a little, so the connection is checked less often.
const CHECK_MS = 30_000;
// How often GitHub is asked for a newer release, while the settings say to.
const RELEASE_MS = 6 * 60 * 60 * 1000;
// How many checks the sparklines remember, this session only.
const HISTORY = 24;

/** Latency per checked service, oldest first; `null` is a failed check. */
export type History = Record<string, (number | null)[]>;

export default function App() {
  const backend = useRef<Backend | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [check, setCheck] = useState<ConnectionCheck | null>(null);
  const [history, setHistory] = useState<History>({});
  const [checking, setChecking] = useState(false);
  const [pending, setPending] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  /** The backend can be called; a snapshot may still fail. */
  const [loaded, setLoaded] = useState(false);
  const [screen, setScreen] = useState<Screen>("Overview");
  const lastPhase = useRef<Phase | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [askClose, setAskClose] = useState(false);
  const [askQuit, setAskQuit] = useState<string[] | null>(null);
  const [quitting, setQuitting] = useState(false);
  /** A start waiting for the user to agree to Cloudflare's terms. */
  const [warpTerms, setWarpTerms] = useState<{ profile: string; label: string } | null>(null);
  const [registering, setRegistering] = useState(false);
  const [release, setRelease] = useState<ReleaseInfo | null>(null);
  /** Apps the update will restart, while its window is open. */
  const [updating, setUpdating] = useState<string[] | null>(null);
  const [systemLanguage, setSystemLanguage] = useState<Language | null>(null);
  const theme = useAppearance(settings);
  // Set while rendering, so everything below renders in the language chosen.
  const lang: Language = !settings || settings.language === "system" ? (systemLanguage ?? "en") : settings.language;
  setLanguage(lang);

  // The app's preferences, and the close button's question while they say to
  // ask. Neither waits for a snapshot: With a config that can't be read there
  // is none, and the window must still close.
  const ready = snapshot !== null;
  useEffect(() => {
    if (!loaded || !backend.current) return;
    const app = backend.current;
    void app.settings().then(setSettings, () => undefined);
    void app.systemLanguage().then(setSystemLanguage, () => setSystemLanguage("en"));
    let stop: (() => void) | undefined;
    let gone = false;
    void app.onCloseRequested(() => setAskClose(true)).then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    let stopNetwork: (() => void) | undefined;
    void app
      .onNetworkNotFollowed(() =>
        toast.warning(t("This network isn't going through Netwend"), {
          description: t("macOS didn't let Netwend change its proxy. Disconnect and connect again to turn the route on here."),
          duration: 20_000,
        }),
      )
      .then((unlisten) => (gone ? unlisten() : (stopNetwork = unlisten)));
    let stopQuit: (() => void) | undefined;
    void app.onQuitRequested(setAskQuit).then((unlisten) => (gone ? unlisten() : (stopQuit = unlisten)));
    return () => {
      gone = true;
      stop?.();
      stopNetwork?.();
      stopQuit?.();
    };
  }, [loaded]);

  // A newer release is announced once; the sidebar keeps saying so after that.
  const announced = useRef<string | null>(null);
  const checkRelease = useCallback(async (announce: boolean) => {
    const found = await backend.current?.releaseInfo().catch(() => null);
    if (!found) return;
    setRelease(found);
    if (!announce || !found.newer || !found.latest || announced.current === found.latest) return;
    announced.current = found.latest;
    toast.info(t("Netwend v{version} is out", { version: found.latest }), {
      description: t("It can be installed from here, without downloading Netwend again."),
      duration: 30_000,
      action: { label: t("Update"), onClick: () => void askUpdate() },
    });
  }, []);

  const checkUpdates = settings?.checkUpdates ?? false;
  useEffect(() => {
    if (!ready || !checkUpdates) return;
    void checkRelease(true);
    const timer = window.setInterval(() => void checkRelease(true), RELEASE_MS);
    return () => window.clearInterval(timer);
  }, [ready, checkUpdates, checkRelease]);

  async function askUpdate() {
    setUpdating((await backend.current?.appsOnRoute().catch(() => [])) ?? []);
  }

  // A slider sends many changes a second: Show each at once, save the last.
  const saveTimer = useRef<number | undefined>(undefined);
  function changeSettings(next: AppSettings) {
    setSettings(next);
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      void backend.current?.setSettings(next).catch((error) => toast.error(t("Settings weren't saved"), { description: errorMessage(error) }));
    }, 250);
  }

  function answerClose(quit: boolean, remember: boolean) {
    setAskClose(false);
    if (remember && settings) changeSettings({ ...settings, onClose: quit ? "quit" : "tray" });
    void backend.current?.closeWindow(quit);
  }

  function cancelQuit() {
    setAskQuit(null);
    void backend.current?.cancelQuit();
  }

  function answerQuit(restart: boolean) {
    setQuitting(true);
    // The app is gone once this is done; it only comes back on a failure.
    void backend.current?.quit(restart).finally(() => {
      setQuitting(false);
      setAskQuit(null);
    });
  }

  const refresh = useCallback(async () => {
    try {
      backend.current ??= await loadBackend();
      setLoaded(true);
      setSnapshot(await backend.current.snapshot());
      setLoadError(null);
    } catch (error) {
      setLoadError(errorMessage(error));
    }
  }, []);

  const runCheck = useCallback(async () => {
    if (!backend.current) return;
    setChecking(true);
    try {
      const result = await backend.current.checkConnection();
      setCheck(result);
      setHistory((previous) => {
        const next: History = { ...previous };
        for (const target of result.targets) {
          next[target.name] = [...(previous[target.name] ?? []), target.ok ? target.ms : null].slice(-HISTORY);
        }
        return next;
      });
    } catch (error) {
      toast.error(t("The connection check didn't run"), { description: errorMessage(error) });
    } finally {
      setChecking(false);
    }
  }, []);

  useEffect(() => {
    void refresh().then(runCheck);
    const snapshots = window.setInterval(() => void refresh(), REFRESH_MS);
    const checks = window.setInterval(() => !document.hidden && void runCheck(), CHECK_MS);
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(snapshots);
      window.clearInterval(checks);
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh, runCheck]);

  // ⌘1 to ⌘7 move between screens, and ⌘, opens Settings.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey)) return;
      const target = [...screens, settingsItem].find((item) => item.key === event.key);
      if (target) {
        event.preventDefault();
        setScreen(target.name);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Whether Discord is installed. Netwend offers Discord, and minds whether
  // it answers, only for people who use it; looked at again when the window
  // comes forward, in case it was installed meanwhile.
  const [discordInstalled, setDiscordInstalled] = useState(false);
  useEffect(() => {
    const api = backend.current;
    if (!ready || !api) return;
    let current = true;
    const look = () => {
      api.installedApps().then(
        (apps) => current && setDiscordInstalled(apps.some((app) => app.name.toLowerCase() === "discord")),
        () => {},
      );
    };
    look();
    window.addEventListener("focus", look);
    return () => {
      current = false;
      window.removeEventListener("focus", look);
    };
  }, [ready]);
  const withDiscord = discordInstalled || (snapshot !== null && discordProfile(snapshot) !== undefined);

  const current = snapshot ? status(snapshot, check, pending, withDiscord) : null;
  // Netwend's own connections follow this computer's route: Only a whole-computer WARP profile changes it.
  const running = snapshot ? activeProfile(snapshot) : undefined;
  const measuredRoute = running?.mode === "global" && running.route === "warp" ? "Cloudflare WARP" : "Direct";
  const monitor = useMonitor(snapshot ? backend.current : null, measuredRoute);
  const phase = current?.phase;

  // Say so when the connection changes, wherever the user is in the app.
  useEffect(() => {
    if (!current || current.phase === "checking" || current.phase === "connecting") return;
    const previous = lastPhase.current;
    lastPhase.current = current.phase;
    if (previous === null || previous === current.phase) return;
    if (current.phase === "connected") toast.success(current.title, { description: current.detail });
    else if (current.phase === "error") toast.error(current.title, { description: current.detail });
  }, [phase]);

  // The menu bar icon lights up while connected. A check in progress keeps
  // whatever it showed before.
  const trayTitle = current && current.phase !== "checking" ? current.title : null;
  useEffect(() => {
    if (!trayTitle || !current || !backend.current) return;
    void backend.current.setTrayState(current.phase === "connected", trayTitle).catch(() => undefined);
  }, [phase, trayTitle]);

  /**
   * Opens the running profile's apps and says how each went. An app open
   * without the route is offered a restart, which `restart` does.
   */
  async function openApps(restart = false) {
    if (!backend.current) return;
    try {
      for (const app of await backend.current.launchApps(restart)) {
        const name = app.name;
        switch (app.outcome) {
          case "opened":
            toast.success(t("{name} opened", { name }));
            break;
          case "restarted":
            toast.success(t("{name} restarted through Netwend", { name }));
            break;
          case "already-routed":
            toast.success(t("{name} is already open through Netwend", { name }));
            break;
          case "open-elsewhere":
            toast.warning(t("{name} is open without Netwend", { name }), {
              description: t("Restart it so its connections go through Netwend."),
              duration: 20_000,
              action: { label: t("Restart"), onClick: () => void openApps(true) },
            });
            break;
          case "missing":
            toast.warning(t("{name} is no longer where the profile says", { name }));
            break;
          default:
            toast.error(t("{name} didn't open", { name }), { description: app.message });
        }
      }
    } catch (error) {
      toast.error(t("The apps didn't open"), { description: errorMessage(error) });
    }
  }

  /**
   * Apps opened through a route that has stopped still point at it, and
   * can't connect: says so, and offers to restart them without it.
   */
  async function offerDirectRestart() {
    if (!backend.current) return;
    const names = await backend.current.appsLeftBehind().catch(() => []);
    if (names.length === 0) return;
    toast.warning(t("{apps} can't connect until restarted", { apps: names.join(", ") }), {
      description: t("The route it was opened through is off."),
      duration: 20_000,
      action: { label: t("Restart"), onClick: () => void restartDirectly() },
    });
  }

  async function restartDirectly() {
    if (!backend.current) return;
    try {
      for (const app of await backend.current.restartAppsDirectly()) {
        if (app.ok) toast.success(t("{name} restarted without Netwend", { name: app.name }));
        else toast.error(t("{name} didn't restart", { name: app.name }), { description: app.message });
      }
    } catch (error) {
      toast.error(t("That didn't work"), { description: errorMessage(error) });
    }
  }

  /** Runs a start or stop, then checks the connection it left behind. */
  async function run(label: string, action: (backend: Backend) => Promise<Snapshot>): Promise<Snapshot | null> {
    if (!backend.current) return null;
    setPending(label);
    try {
      const next = await action(backend.current);
      setSnapshot(next);
      return next;
    } catch (error) {
      toast.error(t("That didn't work"), { description: errorMessage(error) });
      return null;
    } finally {
      setPending(null);
      void runCheck();
    }
  }

  function start(profile: string, label: string, current: Snapshot | null = snapshot) {
    if (current && needsWarpTerms(current, current.profiles.find((candidate) => candidate.name === profile))) {
      setWarpTerms({ profile, label });
      return;
    }
    void run(label, (backend) => backend.start(profile)).then((started) => {
      if (started?.profiles.find((candidate) => candidate.name === profile)?.mode === "application") void openApps();
      if (started) void offerDirectRestart();
    });
  }

  /** Overview's Discord choice: starts the profile for Discord, making one first if there is none. */
  async function connectDiscord() {
    if (!backend.current || !snapshot) return;
    const label = t("Opening {apps}", { apps: "Discord" });
    const existing = discordProfile(snapshot);
    if (existing) {
      start(existing.name, label);
      return;
    }
    try {
      const app = (await backend.current.installedApps()).find((candidate) => candidate.name.toLowerCase() === "discord");
      if (!app) {
        toast.warning(t("Discord isn't installed"), { description: t("Install Discord, then connect again.") });
        return;
      }
      const name = freeDiscordName(snapshot);
      const next = await backend.current.createProfile(name, appRoute(snapshot), [app.path]);
      setSnapshot(next);
      start(name, label, next);
    } catch (error) {
      toast.error(t("That didn't work"), { description: errorMessage(error) });
    }
  }

  /** The user agreed to Cloudflare's terms: register, then start what they asked for. */
  async function agreeToWarpTerms() {
    if (!backend.current || !warpTerms) return;
    setRegistering(true);
    try {
      setSnapshot(await backend.current.registerWarp());
      const { profile, label } = warpTerms;
      setWarpTerms(null);
      void run(label, (backend) => backend.start(profile)).then((started) => {
        if (started) void openApps();
        if (started) void offerDirectRestart();
      });
    } catch (error) {
      toast.error(t("WARP registration didn't work"), { description: errorMessage(error) });
    } finally {
      setRegistering(false);
    }
  }

  const stop = () =>
    void run(t("Disconnecting"), (backend) => backend.stop()).then((stopped) => {
      if (stopped) void offerDirectRestart();
    });

  async function change(action: (backend: Backend) => Promise<Snapshot>) {
    if (!backend.current) return;
    try {
      setSnapshot(await action(backend.current));
    } catch (error) {
      toast.error(t("That didn't work"), { description: errorMessage(error) });
    }
  }

  return (
    <div className="flex h-full bg-bg-0">
      <nav aria-label={t("Sections")} className="grain-host relative flex w-[196px] shrink-0 flex-col bg-bg-1 shadow-[inset_-1px_0_0_var(--color-line)]">
        {/* The window's title bar: drag to move; macOS draws its buttons here. */}
        <div data-tauri-drag-region className="h-[52px] shrink-0" />
        <div className="flex items-center gap-2.5 px-4 pb-5">
          <Logomark className="size-6" live />
          <span className="text-[15px] font-semibold tracking-[-0.025em]">Netwend</span>
        </div>

        <ul className="flex flex-col gap-0.5 px-2">
          {screens.map(({ name, icon: Icon, key }) => {
            const here = screen === name;
            return (
              <li key={name} className="relative">
                {here && (
                  <motion.span
                    layoutId="nav-here"
                    className="absolute inset-0 rounded-md bg-bg-3 shadow-[inset_0_0_0_1px_var(--color-line)]"
                    transition={{ type: "spring", stiffness: 520, damping: 42 }}
                  >
                    {/* A lit fibre end marks where you are. */}
                    <span className="absolute top-1/2 -left-2 h-4 w-[2px] -translate-y-1/2 rounded-full bg-accent shadow-[0_0_8px_var(--color-accent)]" />
                  </motion.span>
                )}
                <button
                  aria-current={here ? "page" : undefined}
                  onClick={() => setScreen(name)}
                  className={clsx(
                    "group relative flex h-8 w-full items-center gap-2.5 rounded-md px-2.5 text-[13px] transition-colors duration-150",
                    here ? "text-fg" : "text-fg-2 hover:text-fg",
                  )}
                >
                  <Icon className={clsx("size-4 transition-colors", here ? "text-accent" : "text-fg-3 group-hover:text-fg-2")} strokeWidth={1.75} aria-hidden />
                  {t(name)}
                  {name === "Monitor" && monitor.running && (
                    <span className="relative">
                      <StatusDot color={palette.accent} size={5} pulse />
                      <span className="sr-only">{t("(measuring)")}</span>
                    </span>
                  )}
                  <kbd className="ml-auto font-mono text-[10.5px] text-fg-3 opacity-0 transition-opacity group-hover:opacity-100">
                    ⌘{key}
                  </kbd>
                </button>
              </li>
            );
          })}
        </ul>

        <ul className="mt-auto px-2 pt-3">
          {[settingsItem].map(({ name, icon: Icon, key }) => {
            const here = screen === name;
            return (
              <li key={name} className="relative">
                {here && (
                  <motion.span
                    layoutId="nav-here"
                    className="absolute inset-0 rounded-md bg-bg-3 shadow-[inset_0_0_0_1px_var(--color-line)]"
                    transition={{ type: "spring", stiffness: 520, damping: 42 }}
                  >
                    <span className="absolute top-1/2 -left-2 h-4 w-[2px] -translate-y-1/2 rounded-full bg-accent shadow-[0_0_8px_var(--color-accent)]" />
                  </motion.span>
                )}
                <button
                  aria-current={here ? "page" : undefined}
                  onClick={() => setScreen(name)}
                  className={clsx(
                    "group relative flex h-8 w-full items-center gap-2.5 rounded-md px-2.5 text-[13px] transition-colors duration-150",
                    here ? "text-fg" : "text-fg-2 hover:text-fg",
                  )}
                >
                  <Icon className={clsx("size-4 transition-colors", here ? "text-accent" : "text-fg-3 group-hover:text-fg-2")} strokeWidth={1.75} aria-hidden />
                  {t(name)}
                  <kbd className="ml-auto font-mono text-[10.5px] text-fg-3 opacity-0 transition-opacity group-hover:opacity-100">⌘{key}</kbd>
                </button>
              </li>
            );
          })}
        </ul>

        <div className="px-4 pt-3 pb-4">
          {current && (
            <div className="mb-3 grid grid-cols-[6px_1fr] items-center gap-x-2" aria-live="polite">
              <StatusDot color={phaseColor[current.phase]} pulse={current.phase === "connected"} size={6} />
              <span className="truncate text-[12px] text-fg-2">{current.label}</span>
              {current.route !== current.label && (
                <span className="col-start-2 line-clamp-2 text-[11.5px] break-words text-fg-3">{current.route}</span>
              )}
            </div>
          )}
          {release?.newer && (
            <button
              type="button"
              onClick={() => void askUpdate()}
              className="mb-3 flex h-8 w-full items-center gap-2 rounded-md bg-accent/12 px-2.5 text-[12.5px] text-fg transition-colors hover:bg-accent/20"
            >
              <Download className="size-3.5 text-accent" aria-hidden />
              {t("Update to v{version}", { version: release.latest ?? "" })}
            </button>
          )}
          {snapshot && <p className="font-mono text-[11px] text-fg-3">v{snapshot.version}</p>}
        </div>
      </nav>

      <main className="relative flex min-w-0 flex-1 flex-col">
        <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-10 h-3" />
        {loadError ? (
          <section className="m-auto max-w-md px-8 text-center">
            <h1 className="text-[20px] font-medium tracking-[-0.02em]">{t("Netwend can't read its settings")}</h1>
            <p className="selectable mt-3 rounded-lg bg-bad/8 p-3 text-left font-mono text-[12px] text-bad">{loadError}</p>
            <p className="mt-3 text-fg-3">{t("Fix the config file, then check again. Nothing on your system was changed.")}</p>
            <Button variant="primary" className="mt-5" onClick={() => void refresh()}>
              <RefreshCw className="size-3.5" aria-hidden />
              {t("Check again")}
            </Button>
          </section>
        ) : !snapshot || !current ? (
          <div className="m-auto flex items-center gap-2 text-fg-3">
            <Activity className="size-4 animate-pulse" aria-hidden />
            {t("Loading")}
          </div>
        ) : (
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={`${screen}-${lang}`}
              className="quiet-scroll min-h-0 flex-1"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -2 }}
              transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            >
              {screen === "Overview" ? (
                <Overview
                  snapshot={snapshot}
                  check={check}
                  history={history}
                  checking={checking}
                  status={current}
                  withDiscord={withDiscord}
                  pending={pending !== null}
                  onCheck={() => void runCheck()}
                  backend={backend.current}
                  onSnapshot={setSnapshot}
                  onStart={start}
                  onConnectDiscord={() => void connectDiscord()}
                  onStop={stop}
                  onOpenApps={() => void openApps()}
                />
              ) : screen === "Monitor" ? (
                <Monitor monitor={monitor} route={measuredRoute} backend={backend.current} />
              ) : screen === "Settings" ? (
                backend.current && settings && (
                  <Settings
                    backend={backend.current}
                    settings={settings}
                    release={release}
                    onChange={changeSettings}
                    onCheckRelease={() => void checkRelease(false)}
                    onUpdate={() => void askUpdate()}
                  />
                )
              ) : screen === "Network" ? (
                backend.current && <Network backend={backend.current} />
              ) : screen === "Route" ? (
                backend.current && <Route backend={backend.current} route={measuredRoute} />
              ) : screen === "DNS" ? (
                backend.current && <Dns backend={backend.current} warpOn={check?.warp?.connected ?? false} />
              ) : screen === "Profiles" ? (
                backend.current && (
                  <Profiles
                    snapshot={snapshot}
                    backend={backend.current}
                    pending={pending !== null}
                    onSnapshot={setSnapshot}
                    onUse={(name) => void change((backend) => backend.useProfile(name))}
                    onStart={start}
                    onStop={stop}
                  />
                )
              ) : (
                backend.current && (
                  <Diagnostics
                    snapshot={snapshot}
                    backend={backend.current}
                    check={check}
                    checking={checking}
                    withDiscord={withDiscord}
                    onCheck={() => void runCheck()}
                    onSnapshot={setSnapshot}
                  />
                )
              )}
            </motion.div>
          </AnimatePresence>
        )}
      </main>

      <CloseDialog open={askClose} onAnswer={answerClose} onCancel={() => setAskClose(false)} />
      <QuitDialog apps={askQuit} busy={quitting} onAnswer={answerQuit} onCancel={cancelQuit} />
      {backend.current && (
        <UpdateDialog
          backend={backend.current}
          release={release}
          apps={updating}
          connected={snapshot?.engine.state === "running"}
          onClose={() => setUpdating(null)}
        />
      )}
      <WarpTermsDialog
        open={warpTerms !== null}
        busy={registering}
        onOpenTerms={() => void backend.current?.openWarpTerms().catch(() => undefined)}
        onAgree={() => void agreeToWarpTerms()}
        onCancel={() => setWarpTerms(null)}
      />

      <Toaster
        theme={theme}
        position="bottom-right"
        gap={8}
        toastOptions={{
          style: {
            background: palette.bg2,
            border: "1px solid var(--color-line-2)",
            color: palette.fg,
            fontFamily: "var(--font-sans)",
            fontSize: "13px",
            borderRadius: "10px",
          },
        }}
      />
    </div>
  );
}
