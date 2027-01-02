import { Activity, Gauge, LoaderCircle, Moon, Network, Power, RefreshCw, RotateCw, Router, Stethoscope, Sun, TriangleAlert, Unplug, Zap } from "lucide-react";
import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Toaster, toast } from "sonner";
import { errorMessage } from "./api";
import { APPEARANCE_KEY, reduceTransparency, useAppearance } from "./appearance";
import { Backdrop } from "./components/Backdrop";
import { CloseDialog } from "./components/CloseDialog";
import { Commands, OPEN_COMMANDS, type Command } from "./components/Commands";
import { dialogOpen } from "./components/Dialog";
import { FirstDnsDialog } from "./components/FirstDnsDialog";
import { OpenAppDialog } from "./components/OpenAppDialog";
import { QuitDialog } from "./components/QuitDialog";
import { screenName, screens, settingsItem, TopBar, type Place, type Screen } from "./components/TopBar";
import { Button } from "./components/ui";
import { UpdateDialog } from "./components/UpdateDialog";
import { WarpTermsDialog } from "./components/WarpTermsDialog";
import { appsProfile, appsRoute, CHOICE_KEY, choiceOf, obstacle, OLD_CHOICE_KEY, sameChoice, seenThrough, wholeProfile, type Choice } from "./connection";
import { activeProfile, enabledApps } from "./describe";
import { useAppLauncher } from "./hooks/useAppLauncher";
import { useChoice } from "./hooks/useChoice";
import { useConnectionCheck } from "./hooks/useConnectionCheck";
import { forgetRouted } from "./hooks/useNetwork";
import { useRelease } from "./hooks/useRelease";
import { useSnapshot } from "./hooks/useSnapshot";
import { fromBackend, language, setLanguage, t, wasDeclined, whereToTell, type Language } from "./i18n";
import { forgetKept, keep as keepValue } from "./kept";
import { monitor, useMonitorRunning } from "./monitor";
import { EASE } from "./motion";
import { setPlatform } from "./platform";
import { forgetRuns, startCheckup } from "./runs";
import { Checkup } from "./screens/Checkup";
import { Connection } from "./screens/Connection";
import { Dns } from "./screens/Dns";
import { Monitor } from "./screens/Monitor";
import { Settings } from "./screens/Settings";
import { Tests } from "./screens/Tests";
import { status, trayText, type Pending, type Phase } from "./status";
import { connectionItems, moreItems, trayAction } from "./tray";
import { withIcons } from "./trayIcons";
import type { AppRule, AppSettings, Backend, Snapshot } from "./types";
import { needsWarpTerms } from "./warp";

/** Says what didn't work. What the user called off themselves is no error. */
function failed(title: string, error: unknown) {
  const message = errorMessage(error);
  if (wasDeclined(message)) toast.info(fromBackend(message));
  else toast.error(title, { description: fromBackend(message) });
}

/** Until the settings are read, no site is checked. */
const NO_SITES: string[] = [];

export default function App() {
  const { backend, snapshot, setSnapshot, loadError, refresh } = useSnapshot();
  const [pending, setPending] = useState<Pending | null>(null);
  /** What the last start or stop couldn't put back; shown on Connection until the next one. */
  const [warnings, setWarnings] = useState<string[]>([]);
  const told = snapshot?.warnings?.join("\n") ?? "";
  useEffect(() => {
    if (told) setWarnings(told.split("\n"));
  }, [told]);
  /** Why the last start or stop didn't work; shown on Connection until the next one. */
  const [failure, setFailure] = useState<string | null>(null);
  const [screen, setScreen] = useState<Screen>("Connection");
  const onScreen = useRef(screen);
  onScreen.current = screen;
  const lastPhase = useRef<Phase | null>(null);
  const [commanding, setCommanding] = useState(false);
  const measuring = useMonitorRunning();
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [askClose, setAskClose] = useState(false);
  const [closing, setClosing] = useState(false);
  const [askQuit, setAskQuit] = useState<string[] | null>(null);
  const [quitting, setQuitting] = useState(false);
  /** A start waiting for the user to agree to Cloudflare's terms. */
  const [warpTerms, setWarpTerms] = useState<Choice | null>(null);
  /** A start waiting for the user to say whether its only app should open. */
  const [askOpen, setAskOpen] = useState<{ app: AppRule; choice: Choice; from: Snapshot } | null>(null);
  const [registering, setRegistering] = useState(false);
  /** Apps the update will restart, while its window is open. */
  const [updating, setUpdating] = useState<string[] | null>(null);
  const [systemLanguage, setSystemLanguage] = useState<Language | null>(null);
  // Set while rendering, so everything below renders in the language chosen
  // and with this system's words. Until the settings are read, the language
  // of last time stays.
  const lang: Language = !settings ? language() : settings.language === "system" ? (systemLanguage ?? language()) : settings.language;
  setLanguage(lang);
  if (snapshot) setPlatform(snapshot.platform);
  const theme = useAppearance(settings, lang);

  const loadSettings = useCallback(() => {
    if (!backend) return;
    setSettingsError(null);
    void backend.settings().then(setSettings, (error) => setSettingsError(errorMessage(error)));
    void backend.systemLanguage().then(setSystemLanguage, () => setSystemLanguage("en"));
  }, [backend]);

  // The app's preferences, and what the backend says on its own: the close
  // button's question, a quit that was held back, a network left behind.
  // None of it waits for a snapshot: With a config that can't be read there
  // is none, and the window must still close.
  useEffect(() => {
    if (!backend) return;
    loadSettings();
    let gone = false;
    const stops: (() => void)[] = [];
    const keep = (listening: Promise<() => void>) =>
      void listening.then(
        (unlisten) => (gone ? unlisten() : stops.push(unlisten)),
        () => undefined,
      );
    keep(backend.onCloseRequested(() => setAskClose(true)));
    keep(
      backend.onNetworkNotFollowed(() =>
        toast.warning(t("This network isn't going through Netwend"), {
          description: t("The system didn't let Netwend change its proxy. Disconnect and connect again to turn the route on here."),
          duration: 20_000,
        }),
      ),
    );
    keep(backend.onQuitRequested(setAskQuit));
    keep(
      backend.onQuitFailed((message) => {
        setQuitting(false);
        setAskQuit(null);
        toast.error(t("Netwend didn't quit"), {
          description: (
            <>
              {t("It couldn't put this computer's settings back, so it kept running. Quit again to quit anyway; the settings then stay as they are.")}
              <span className="selectable mt-1 block tabular text-[0.75rem]">{fromBackend(message)}</span>
            </>
          ),
          duration: Infinity,
          // One notice, however often quitting is tried.
          id: "quit-failed",
        });
      }),
    );
    return () => {
      gone = true;
      stops.forEach((stop) => stop());
    };
  }, [backend, loadSettings]);

  const askUpdate = useCallback(async () => {
    setUpdating((await backend?.appsOnRoute().catch(() => [])) ?? []);
  }, [backend]);
  const { release, checkRelease } = useRelease(snapshot ? backend : null, settings?.checkUpdates ?? false, () => void askUpdate());

  // A slider sends many changes a second: Show each at once, save the last.
  const saveTimer = useRef<number | undefined>(undefined);
  function changeSettings(next: AppSettings) {
    setSettings(next);
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      void backend?.setSettings(next).catch((error) => failed(t("Settings weren't saved"), error));
    }, 250);
  }

  /** The close question's answer. A choice to remember is saved before the window goes, since quitting ends the app at once. */
  async function answerClose(quit: boolean, remember: boolean) {
    if (!backend) return;
    if (remember && settings) {
      const next: AppSettings = { ...settings, onClose: quit ? "quit" : "tray" };
      setSettings(next);
      window.clearTimeout(saveTimer.current);
      setClosing(true);
      try {
        await backend.setSettings(next);
      } catch (error) {
        failed(t("Settings weren't saved"), error);
      } finally {
        setClosing(false);
      }
    }
    setAskClose(false);
    void backend.closeWindow(quit).catch((error) => failed(t("That didn't work"), error));
  }

  function cancelQuit() {
    setAskQuit(null);
    void backend?.cancelQuit().catch(() => undefined);
  }

  function answerQuit(restart: boolean) {
    if (!backend) return;
    setQuitting(true);
    // The app is gone once this is done; it only comes back on a failure.
    void backend
      .quit(restart)
      .catch((error) => failed(t("Netwend didn't quit"), error))
      .finally(() => {
        setQuitting(false);
        setAskQuit(null);
      });
  }

  // The modifier with 1 to 5 moves between screens, and with a comma opens
  // Settings. A dialog in front keeps the screen behind it where it is.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || dialogOpen()) return;
      if (event.key.toLowerCase() === "k") {
        event.preventDefault();
        setCommanding(true);
        return;
      }
      const target = [...screens, settingsItem].find((item) => item.key === event.key);
      if (target) {
        event.preventDefault();
        setScreen(target.name);
      }
    };
    const onCommands = () => setCommanding(true);
    window.addEventListener("keydown", onKey);
    window.addEventListener(OPEN_COMMANDS, onCommands);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener(OPEN_COMMANDS, onCommands);
    };
  }, []);

  const ready = snapshot !== null;
  const sites = settings?.sites ?? NO_SITES;

  // Netwend's own connections follow this computer's route: Only the WARP app, for the whole computer, changes it.
  const running = snapshot ? activeProfile(snapshot) : undefined;
  const measuredRoute = running?.mode === "global" && running.route === "warp" ? "Cloudflare WARP" : "Direct";
  const { check, history, checking, runCheck } = useConnectionCheck(ready ? backend : null, sites, running !== undefined);
  const { choice, choose, forgetChoice } = useChoice(snapshot);
  const { openApp, offerRestart, elsewhere, forget } = useAppLauncher(backend, screen === "Connection");
  const current = snapshot ? status(snapshot, check, pending) : null;
  const phase = current?.phase;

  useEffect(() => {
    monitor.attach(ready ? backend : null, measuredRoute);
  }, [ready, backend, measuredRoute]);

  // Say so when the connection changes, on every screen but Connection, which
  // says it itself.
  useEffect(() => {
    if (!current || current.phase === "checking" || current.phase === "connecting") return;
    const previous = lastPhase.current;
    lastPhase.current = current.phase;
    if (previous === null || previous === current.phase || screen === "Connection") return;
    if (current.phase === "connected") toast.success(current.title, { description: current.detail });
    else if (current.phase === "error") toast.error(current.title, { description: current.detail });
  }, [phase]);

  // The menu bar icon lights up while connected. A check in progress keeps
  // whatever it showed before.
  const trayTitle = current && current.phase !== "checking" ? trayText(current) : null;
  useEffect(() => {
    if (!trayTitle || !current || !backend) return;
    void backend.setTrayState(current.phase === "connected", trayTitle).catch(() => undefined);
  }, [phase, trayTitle, backend]);

  /** Runs a start or stop, then checks the connection it left behind. */
  async function run(change: Pending, action: (backend: Backend) => Promise<Snapshot>): Promise<Snapshot | null> {
    if (!backend) return null;
    setPending(change);
    setWarnings([]);
    setFailure(null);
    try {
      const next = await action(backend);
      setSnapshot(next);
      return next;
    } catch (error) {
      const message = errorMessage(error);
      const { stays, passes } = whereToTell(message, onScreen.current === "Connection");
      if (stays) setFailure(message);
      if (passes) failed(t("That didn't work"), error);
      surface();
      return null;
    } finally {
      forgetRouted();
      // The old check is about the route from before: Stay "connecting"
      // until the new one is in, so it isn't read against what runs now.
      await runCheck();
      setPending(null);
    }
  }

  /** Set while something chosen in the icon's menu runs: What needs an answer then brings the window to the front. */
  const fromTray = useRef(false);
  const surface = () => {
    if (fromTray.current) void backend?.showWindow().catch(() => undefined);
  };

  /** Connects as chosen, once Cloudflare's terms are agreed to where they are needed. */
  async function connect(choice: Choice, from: Snapshot | null = snapshot) {
    if (!from) return;
    if (needsWarpTerms(from, choice)) {
      setWarpTerms(choice);
      surface();
    } else await startChoice(choice, from);
  }

  async function startChoice(choice: Choice, from: Snapshot, answered?: boolean) {
    const { scope, method } = choice;
    const whole = wholeProfile(from, method);
    const chosen = scope === "apps" || !whole ? (appsProfile(from)?.apps.filter((app) => app.enabled) ?? []) : [];
    // One chosen app is what the user connects for: It can open by itself.
    // With more, they open the ones they want.
    const only = chosen.length === 1 ? chosen[0] : null;
    const opens = answered ?? settings?.openApp === "open";
    if (only && answered === undefined && settings?.openApp === "ask") {
      setAskOpen({ app: only, choice, from });
      surface();
      return;
    }
    forget();
    const started = await run({ stopping: false }, (api) => (scope === "apps" || !whole ? api.startApps(appsRoute[method]) : api.start(whole.name)));
    if (!started) return;
    const opened = only && opens ? await open(only.executable, { itself: true }) : null;
    if (await offerRestart(opened?.outcome === "open-elsewhere" ? opened.name : undefined)) surface();
  }

  /** Opens an app through the route. One that didn't open is shown on Connection. */
  async function open(executable: string, how?: { restart?: boolean; itself?: boolean }) {
    const opened = await openApp(executable, how);
    if (!opened?.ok && fromTray.current) {
      setScreen("Connection");
      surface();
    }
    return opened;
  }

  /** Whether the only chosen app opens, now and from now on; then connects as they asked. */
  function answerOpen(open: boolean) {
    if (!askOpen) return;
    if (settings) changeSettings({ ...settings, openApp: open ? "open" : "never" });
    setAskOpen(null);
    void startChoice(askOpen.choice, askOpen.from, open);
  }

  /** Whether a new user wants other DNS servers: The DNS screen has them. */
  function answerDns(change: boolean) {
    if (settings) changeSettings({ ...settings, askDns: false });
    if (change) setScreen("DNS");
  }

  /** The user agreed to Cloudflare's terms: register, then connect as they asked. */
  async function agreeToWarpTerms() {
    if (!backend || !warpTerms) return;
    setRegistering(true);
    try {
      const next = await backend.registerWarp();
      setSnapshot(next);
      setWarpTerms(null);
      void startChoice(warpTerms, next);
    } catch (error) {
      failed(t("WARP registration didn't work"), error);
    } finally {
      setRegistering(false);
    }
  }

  /** Puts back what an earlier route left; the system may ask for a password. */
  async function putBack() {
    await run({ stopping: true }, (api) => api.putBack());
  }

  async function stop() {
    forget();
    const stopped = await run({ stopping: true }, (api) => api.stop());
    if (stopped && (await offerRestart())) surface();
  }

  /** Connects as chosen, or shows Connection, which says what is missing. */
  async function connectOrAsk(wanted: Choice | null) {
    if (!snapshot || !wanted) return;
    if (!obstacle(snapshot, wanted) && (wanted.scope === "all" || enabledApps(appsProfile(snapshot)).length > 0)) return connect(wanted);
    setScreen("Connection");
    surface();
  }

  function go(next: Screen, place?: Place) {
    if (place) keepValue("tests.tab", place.tab);
    if (place?.host) keepValue("tests.host", place.host);
    setScreen(next);
  }

  /** Opens the page where the user's router is set up. */
  async function openRouter() {
    if (!backend) return;
    if (running?.mode === "global" && (running.route === "tunnel" || running.route === "tor")) {
      surface();
      toast.info(t("Your browser can't reach your router right now"), { description: t("The whole computer is connected through a tunnel, which leaves your own network. Disconnect first.") });
      return;
    }
    try {
      await backend.openRouterPage();
      toast.success(t("Your router's page opens in your browser"), { description: t("The user name and password are often on a label on the router. Netwend never sees them."), duration: 10_000 });
    } catch (error) {
      surface();
      failed(t("Your router's page didn't open"), error);
    }
  }

  function checkUp() {
    if (backend) void startCheckup(backend, sites);
    go("Checkup");
  }

  function switchTheme() {
    if (settings) changeSettings({ ...settings, theme: theme === "dark" ? "light" : "dark" });
  }

  // The icon's menu has what the window would do. It is sent again after
  // each choice in it, since the system moves the mark by itself.
  const [chosenInTray, setChosenInTray] = useState(0);
  const menu = snapshot && choice ? { connection: connectionItems({ snapshot, choice, pending: pending !== null }), more: moreItems(release) } : null;
  const written = JSON.stringify([lang, menu]);
  useEffect(() => {
    if (!backend || !menu) return;
    let old = false;
    void Promise.all([withIcons(backend, menu.connection), withIcons(backend, menu.more)]).then(([connection, more]) =>
      old ? undefined : backend.setMenus(connection, more).catch(() => undefined),
    );
    return () => {
      old = true;
    };
  }, [backend, written, chosenInTray]);

  /** Does what was chosen in the icon's menu. */
  async function fromMenu(id: string) {
    const action = trayAction(id);
    if (!action || !snapshot || !choice) return;
    fromTray.current = true;
    setChosenInTray((count) => count + 1);
    try {
      switch (action.do) {
        case "connect":
          return await connectOrAsk(choice);
        case "disconnect":
          return await stop();
        case "method":
        case "scope": {
          const next = choose(action.do === "method" ? { method: action.method } : { scope: action.scope });
          // While connected, another answer counts right away.
          if (running && next && !sameChoice(choiceOf(snapshot, running), next)) await connectOrAsk(next);
          return;
        }
        case "app":
          await open(action.executable);
          return;
        case "go":
          // An open question stays in front of what it is about.
          if (!dialogOpen()) setScreen(action.screen);
          return surface();
        case "commands":
          surface();
          if (!dialogOpen()) window.dispatchEvent(new Event(OPEN_COMMANDS));
          return;
        case "theme":
          return switchTheme();
        case "router":
          return await openRouter();
        case "update":
          surface();
          return await askUpdate();
      }
    } finally {
      fromTray.current = false;
    }
  }
  const hear = useRef(fromMenu);
  hear.current = fromMenu;
  useEffect(() => {
    if (!backend) return;
    let gone = false;
    let end: (() => void) | undefined;
    void backend.onTrayAction((id) => void hear.current(id)).then(
      (unlisten) => (gone ? unlisten() : (end = unlisten)),
      () => undefined,
    );
    return () => {
      gone = true;
      end?.();
    };
  }, [backend]);

  /** What the command list offers now. */
  function commands(): Command[] {
    if (!snapshot || !backend) return [];
    const connection = t("Connection");
    const list: Command[] = [];
    if (!pending) {
      if (running) list.push({ label: t("Disconnect"), group: connection, icon: Unplug, run: () => void stop() });
      else list.push({ label: t("Connect"), group: connection, icon: Power, run: () => void connectOrAsk(choice) });
      list.push({ label: t("Check again"), group: connection, icon: RotateCw, run: () => void runCheck() });
    }
    list.push(
      { label: t("Why is my internet slow?"), group: t("Checkup"), icon: Stethoscope, run: checkUp },
      { label: t("Router page"), group: t("Checkup"), icon: Router, run: () => void openRouter() },
      measuring
        ? { label: t("Pause measuring"), group: t("Monitor"), icon: Activity, run: monitor.pause }
        : { label: t("Start measuring"), group: t("Monitor"), icon: Activity, run: () => (monitor.start(), go("Monitor")) },
      { label: t("This connection"), group: t("Tests"), icon: Network, run: () => go("Tests", { tab: "connection" }) },
      { label: t("Trace a route"), group: t("Tests"), icon: Zap, run: () => go("Tests", { tab: "site" }) },
      { label: t("Under load"), group: t("Tests"), icon: Gauge, run: () => go("Tests", { tab: "load" }) },
      ...[...screens, settingsItem].map((item): Command => ({ label: screenName(item.name), group: t("Screen"), icon: item.icon, run: () => go(item.name) })),
    );
    if (settings) {
      const dark = theme === "dark";
      list.push({
        label: dark ? t("Use the light theme") : t("Use the dark theme"),
        group: t("Appearance"),
        icon: dark ? Sun : Moon,
        run: () => changeSettings({ ...settings, theme: dark ? "light" : "dark" }),
      });
    }
    return list;
  }

  /** Netwend's files are gone: What this window kept of them goes too, and the settings are read again. */
  function forgetEverything() {
    for (const key of [CHOICE_KEY, OLD_CHOICE_KEY, APPEARANCE_KEY]) localStorage.removeItem(key);
    reduceTransparency(false);
    forgetChoice();
    forgetKept();
    forgetRuns();
    monitor.reset();
    loadSettings();
    void runCheck();
  }

  return (
    <MotionConfig reducedMotion="user">
      <div className="relative h-full bg-bg-0">
        <Backdrop />
        <TopBar
          theme={theme}
          onTheme={switchTheme}
          power={snapshot && choice ? { on: running !== undefined, busy: pending !== null, press: () => void (running ? stop() : connectOrAsk(choice)) } : null}
          screen={screen} onGo={setScreen} status={current} release={release} onUpdate={() => void askUpdate()} />

        <main className="relative flex h-full flex-col">
          {!snapshot || !current || !backend || !choice ? (
            loadError ? (
              <section className="m-auto max-w-md px-8 text-center">
                <h1 className="text-[1.0625rem] font-semibold">{t("Netwend can't read its settings")}</h1>
                <p role="alert" className="selectable mt-3 rounded-lg bg-bad/8 p-3 text-left tabular text-[0.75rem] text-bad">
                  {fromBackend(loadError)}
                </p>
                <p className="mt-3 text-fg-2">{t("Fix the config file, then check again. Nothing on your system was changed.")}</p>
                <Button variant="primary" className="mt-5" onClick={() => void refresh()}>
                  <RefreshCw className="size-3.5" aria-hidden />
                  {t("Check again")}
                </Button>
              </section>
            ) : (
              <div className="m-auto flex items-center gap-2 text-fg-3" role="status">
                <LoaderCircle className="size-4 animate-spin" aria-hidden />
                {t("Loading")}
              </div>
            )
          ) : (
            <>
              {loadError && (
                // An older snapshot is still good to look at: Say what failed and keep the screen.
                <div role="alert" className="mt-14 flex shrink-0 items-center gap-2.5 bg-warn/8 px-5 py-2 text-[0.8125rem] text-warn">
                  <TriangleAlert className="size-4 shrink-0" aria-hidden />
                  <span className="selectable min-w-0 flex-1">
                    {t("Netwend can't read its state right now, so this may be out of date: {error}", { error: fromBackend(loadError) })}
                  </span>
                  <Button size="sm" onClick={() => void refresh()}>
                    {t("Check again")}
                  </Button>
                </div>
              )}
              <ScreenArea name={`${screen}-${lang}`}>
                {screen === "Connection" ? (
                  <Connection
                    snapshot={snapshot}
                    choice={choice}
                    choose={choose}
                    backend={backend}
                    check={check}
                    history={history}
                    checking={checking}
                    status={current}
                    warnings={warnings}
                    failure={failure}
                    onPutBack={() => void putBack()}
                    sites={settings && sites}
                    pending={pending !== null}
                    onSnapshot={setSnapshot}
                    onSites={(next) => settings && changeSettings({ ...settings, sites: next })}
                    onCheck={() => void runCheck()}
                    onConnect={(wanted, from) => void connect(wanted, from)}
                    onStop={() => void stop()}
                    elsewhere={elsewhere}
                    onOpenApp={(executable, restart) => open(executable, { restart })}
                    onLeave={forget}
                    onGo={go}
                    onCheckup={checkUp}
                  />
                ) : screen === "Checkup" ? (
                  <Checkup backend={backend} sites={sites} onRouter={() => void openRouter()} onGo={go} />
                ) : screen === "Monitor" ? (
                  <Monitor
                    backend={backend}
                    route={measuredRoute}
                    logging={settings?.outageLog ?? false}
                    onLog={() => settings && changeSettings({ ...settings, outageLog: true })}
                  />
                ) : screen === "Settings" ? (
                  settings ? (
                    <Settings
                      backend={backend}
                      snapshot={snapshot}
                      warp={check?.warp ?? null}
                      settings={settings}
                      release={release}
                      onChange={changeSettings}
                      onSnapshot={setSnapshot}
                      onDataRemoved={forgetEverything}
                      onCheckRelease={() => checkRelease(false)}
                      onUpdate={() => void askUpdate()}
                      onRouter={() => void openRouter()}
                    />
                  ) : (
                    <section className="grid h-full place-content-center px-8 text-center">
                      {settingsError ? (
                        <>
                          <h1 className="text-[1.0625rem] font-semibold">{t("Netwend can't read its preferences")}</h1>
                          <p role="alert" className="selectable mt-3 rounded-lg bg-bad/8 p-3 text-left tabular text-[0.75rem] text-bad">
                            {fromBackend(settingsError)}
                          </p>
                          <Button variant="primary" className="mt-5" onClick={loadSettings}>
                            <RefreshCw className="size-3.5" aria-hidden />
                            {t("Try again")}
                          </Button>
                        </>
                      ) : (
                        <p className="text-fg-3" role="status">
                          {t("Loading")}
                        </p>
                      )}
                    </section>
                  )
                ) : screen === "Tests" ? (
                  <Tests backend={backend} route={measuredRoute} through={seenThrough(running)} sites={sites} />
                ) : (
                  <Dns backend={backend} warpOn={check?.warp?.connected ?? false} />
                )}
              </ScreenArea>
            </>
          )}
        </main>

        <Commands open={commanding} commands={commands()} onClose={() => setCommanding(false)} />
        <CloseDialog open={askClose} busy={closing} onAnswer={(quit, remember) => void answerClose(quit, remember)} onCancel={() => setAskClose(false)} />
        <QuitDialog apps={askQuit} busy={quitting} onAnswer={answerQuit} onCancel={cancelQuit} />
        {backend && (
          <UpdateDialog
            backend={backend}
            release={release}
            apps={updating}
            connected={snapshot?.engine.state === "running"}
            onClose={() => setUpdating(null)}
          />
        )}
        {backend && <OpenAppDialog backend={backend} app={askOpen?.app ?? null} onAnswer={answerOpen} onCancel={() => setAskOpen(null)} />}
        <FirstDnsDialog open={ready && snapshot.platform !== "linux" && settings?.askDns === true && !askClose && !askQuit} onAnswer={answerDns} />
        <WarpTermsDialog
          open={warpTerms !== null}
          apps={warpTerms?.scope === "apps"}
          busy={registering}
          onOpenTerms={() => void backend?.openWarpTerms().catch(() => undefined)}
          onAgree={() => void agreeToWarpTerms()}
          onCancel={() => setWarpTerms(null)}
        />

        <Toaster
          theme={theme}
          position="bottom-right"
          gap={8}
          closeButton
          containerAriaLabel={t("Notifications")}
          toastOptions={{ closeButtonAriaLabel: t("Close") }}
        />
      </div>
    </MotionConfig>
  );
}

/** Where the screen is drawn; one gives way to the next with a short fade. */
function ScreenArea({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <AnimatePresence mode="wait" initial={false}>
      <motion.div
        key={name}
        className="min-h-0 flex-1"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.12, ease: EASE }}
      >
        {children}
      </motion.div>
    </AnimatePresence>
  );
}
