import clsx from "clsx";
import { Activity, RefreshCw, TriangleAlert } from "lucide-react";
import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Toaster, toast } from "sonner";
import { errorMessage } from "./api";
import { APPEARANCE_KEY, useAppearance } from "./appearance";
import { CloseDialog } from "./components/CloseDialog";
import { dialogOpen } from "./components/Dialog";
import { QuitDialog } from "./components/QuitDialog";
import { screens, settingsItem, Sidebar, type Screen } from "./components/Sidebar";
import { Button } from "./components/ui";
import { UpdateDialog } from "./components/UpdateDialog";
import { WarpTermsDialog } from "./components/WarpTermsDialog";
import { appsRoute, CHOICE_KEY, OLD_CHOICE_KEY, wholeProfile, type Choice } from "./connection";
import { activeProfile } from "./describe";
import { useAppLauncher } from "./hooks/useAppLauncher";
import { useConnectionCheck } from "./hooks/useConnectionCheck";
import { useRelease } from "./hooks/useRelease";
import { useSnapshot } from "./hooks/useSnapshot";
import { fromBackend, language, setLanguage, t, type Language } from "./i18n";
import { forgetKept } from "./kept";
import { monitor } from "./monitor";
import { EASE } from "./motion";
import { palette } from "./palette";
import { platform, setPlatform } from "./platform";
import { forgetRuns } from "./runs";
import { Connection } from "./screens/Connection";
import { Dns } from "./screens/Dns";
import { Monitor } from "./screens/Monitor";
import { Settings } from "./screens/Settings";
import { Tests } from "./screens/Tests";
import { status, trayText, type Pending, type Phase } from "./status";
import type { AppSettings, Backend, Snapshot } from "./types";
import { needsWarpTerms } from "./warp";

const failed = (title: string, error: unknown) => toast.error(title, { description: fromBackend(errorMessage(error)) });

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
  const [screen, setScreen] = useState<Screen>("Connection");
  const lastPhase = useRef<Phase | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [askClose, setAskClose] = useState(false);
  const [closing, setClosing] = useState(false);
  const [askQuit, setAskQuit] = useState<string[] | null>(null);
  const [quitting, setQuitting] = useState(false);
  /** A start waiting for the user to agree to Cloudflare's terms. */
  const [warpTerms, setWarpTerms] = useState<Choice | null>(null);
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
              <span className="selectable mt-1 block font-mono text-[0.75rem]">{fromBackend(message)}</span>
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

  // The modifier with 1 to 4 moves between screens, and with a comma opens
  // Settings. A dialog in front keeps the screen behind it where it is.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || dialogOpen()) return;
      const target = [...screens, settingsItem].find((item) => item.key === event.key);
      if (target) {
        event.preventDefault();
        setScreen(target.name);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const ready = snapshot !== null;
  const sites = settings?.sites ?? NO_SITES;

  // Netwend's own connections follow this computer's route: Only the WARP app, for the whole computer, changes it.
  const running = snapshot ? activeProfile(snapshot) : undefined;
  const measuredRoute = running?.mode === "global" && running.route === "warp" ? "Cloudflare WARP" : "Direct";
  const { check, history, checking, runCheck } = useConnectionCheck(ready ? backend : null, sites, running !== undefined);
  const { openApps, offerDirectRestart } = useAppLauncher(backend);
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
    try {
      const next = await action(backend);
      setSnapshot(next);
      return next;
    } catch (error) {
      failed(t("That didn't work"), error);
      return null;
    } finally {
      // The old check is about the route from before: Stay "connecting"
      // until the new one is in, so it isn't read against what runs now.
      await runCheck();
      setPending(null);
    }
  }

  /** Connects as chosen, once Cloudflare's terms are agreed to where they are needed. */
  function connect(choice: Choice, from: Snapshot | null = snapshot) {
    if (!from) return;
    if (needsWarpTerms(from, choice)) setWarpTerms(choice);
    else startChoice(choice, from);
  }

  function startChoice({ scope, method }: Choice, from: Snapshot) {
    const whole = wholeProfile(from, method);
    void run({ stopping: false }, (api) => (scope === "apps" || !whole ? api.startApps(appsRoute[method]) : api.start(whole.name))).then((started) => {
      if (!started) return;
      if (scope === "apps") void openApps();
      void offerDirectRestart();
    });
  }

  /** The user agreed to Cloudflare's terms: register, then connect as they asked. */
  async function agreeToWarpTerms() {
    if (!backend || !warpTerms) return;
    setRegistering(true);
    try {
      const next = await backend.registerWarp();
      setSnapshot(next);
      setWarpTerms(null);
      startChoice(warpTerms, next);
    } catch (error) {
      failed(t("WARP registration didn't work"), error);
    } finally {
      setRegistering(false);
    }
  }

  const stop = () =>
    void run({ stopping: true }, (api) => api.stop()).then((stopped) => {
      if (stopped) void offerDirectRestart();
    });

  /** Netwend's files are gone: What this window kept of them goes too, and the settings are read again. */
  function forgetEverything() {
    for (const key of [CHOICE_KEY, OLD_CHOICE_KEY, APPEARANCE_KEY]) localStorage.removeItem(key);
    forgetKept();
    forgetRuns();
    monitor.reset();
    loadSettings();
    void runCheck();
  }

  return (
    <MotionConfig reducedMotion="user">
      <div className="flex h-full bg-bg-0">
        <Sidebar
          screen={screen}
          onGo={setScreen}
          status={current}
          release={release}
          version={snapshot?.version ?? null}
          onUpdate={() => void askUpdate()}
        />

        <main className="relative flex min-w-0 flex-1 flex-col">
          {platform() === "macos" && <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-10 h-3" />}
          {!snapshot || !current || !backend ? (
            loadError ? (
              <section className="m-auto max-w-md px-8 text-center">
                <h1 className="text-[1.25rem] font-medium tracking-[-0.02em]">{t("Netwend can't read its settings")}</h1>
                <p role="alert" className="selectable mt-3 rounded-lg bg-bad/8 p-3 text-left font-mono text-[0.75rem] text-bad">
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
                <Activity className="size-4 animate-pulse" aria-hidden />
                {t("Loading")}
              </div>
            )
          ) : (
            <>
              {loadError && (
                // An older snapshot is still good to look at: Say what failed and keep the screen.
                <div role="alert" className="flex shrink-0 items-center gap-2.5 border-b border-line bg-warn/8 px-6 py-2 text-[0.78125rem] text-warn">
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
                    backend={backend}
                    check={check}
                    history={history}
                    checking={checking}
                    status={current}
                    warnings={warnings}
                    sites={settings && sites}
                    pending={pending !== null}
                    onSnapshot={setSnapshot}
                    onSites={(next) => settings && changeSettings({ ...settings, sites: next })}
                    onCheck={() => void runCheck()}
                    onConnect={connect}
                    onStop={stop}
                    onOpenApps={() => void openApps()}
                  />
                ) : screen === "Monitor" ? (
                  <Monitor route={measuredRoute} />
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
                    />
                  ) : (
                    <section className="m-auto max-w-md px-8 py-10 text-center">
                      {settingsError ? (
                        <>
                          <h1 className="text-[1.25rem] font-medium tracking-[-0.02em]">{t("Netwend can't read its preferences")}</h1>
                          <p role="alert" className="selectable mt-3 rounded-lg bg-bad/8 p-3 text-left font-mono text-[0.75rem] text-bad">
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
                  <Tests backend={backend} route={measuredRoute} sites={sites} />
                ) : (
                  <Dns backend={backend} warpOn={check?.warp?.connected ?? false} />
                )}
              </ScreenArea>
            </>
          )}
        </main>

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
          toastOptions={{
            closeButtonAriaLabel: t("Close"),
            style: {
              background: palette.bg2,
              border: "1px solid var(--color-line-2)",
              color: palette.fg,
              fontFamily: "var(--font-sans)",
              fontSize: "0.8125rem",
              borderRadius: "10px",
            },
          }}
        />
      </div>
    </MotionConfig>
  );
}

/**
 * Where the screen is drawn. It scrolls when the window is too small for the
 * screen, with a thin bar, and a soft edge at the bottom says there is more
 * below.
 */
function ScreenArea({ name, children }: { name: string; children: React.ReactNode }) {
  const scroller = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);

  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    const measure = () => setMore(element.scrollHeight - element.scrollTop - element.clientHeight > 8);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    if (element.firstElementChild) observer.observe(element.firstElementChild);
    element.addEventListener("scroll", measure, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", measure);
    };
  }, [name]);

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={name}
          ref={scroller}
          className="thin-scroll min-h-0 flex-1"
          initial={{ opacity: 0, y: 4 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -2 }}
          transition={{ duration: 0.16, ease: EASE }}
        >
          {children}
        </motion.div>
      </AnimatePresence>
      <div
        aria-hidden
        className={clsx(
          "pointer-events-none absolute inset-x-0 bottom-0 h-8 bg-[linear-gradient(0deg,var(--color-bg-0),transparent)] transition-opacity duration-200",
          more ? "opacity-100" : "opacity-0",
        )}
      />
    </div>
  );
}
