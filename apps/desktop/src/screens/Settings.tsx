import { ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { reduceTransparency, transparencyReduced } from "../appearance";
import { Choices, Panel, Row, Segmented, Switch } from "../components/controls";
import { Button, Page, SectionLabel } from "../components/ui";
import { fromBackend, t } from "../i18n";
import { platform } from "../platform";
import type { AppSettings, Backend, OnClose, OpenApp, ReleaseInfo, Snapshot, Theme, WarpStatus } from "../types";
import { Installation } from "./settings/Installation";
import { RemoveData } from "./settings/RemoveData";
import { TunnelSection } from "./settings/TunnelSection";

/** Where the icon lives while the window is closed: the menu bar on a Mac, the notification area on Windows, the system tray on Linux. */
function trayWords(): { keep: string; starts: string; login: string } {
  switch (platform()) {
    case "macos":
      return {
        keep: t("Keep running in the menu bar"),
        starts: t("Starts in the menu bar, without the window."),
        login: t("Open when you log in"),
      };
    case "windows":
      return {
        keep: t("Keep running in the notification area"),
        starts: t("Starts in the notification area, without the window."),
        login: t("Open when you sign in"),
      };
    case "linux":
      return {
        keep: t("Keep running in the system tray"),
        starts: t("Starts in the system tray, without the window."),
        login: t("Open when you log in"),
      };
  }
}

export function Settings({
  backend,
  snapshot,
  warp,
  settings,
  release,
  onChange,
  onSnapshot,
  onDataRemoved,
  onCheckRelease,
  onUpdate,
  onRouter,
}: {
  backend: Backend;
  snapshot: Snapshot;
  /** WARP's own word on its state, when it is there. */
  warp: WarpStatus | null;
  settings: AppSettings;
  release: ReleaseInfo | null;
  onChange(settings: AppSettings): void;
  onSnapshot(snapshot: Snapshot): void;
  /** Netwend's files were removed. */
  onDataRemoved(): void;
  /** Asks GitHub now; resolves when it has answered. */
  onCheckRelease(): Promise<void>;
  onUpdate(): void;
  /** Opens the router's own page. */
  onRouter(): void;
}) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  /** The first press asks, the second deletes. */
  const [sure, setSure] = useState(false);
  const [cleared, setCleared] = useState(false);
  const [checking, setChecking] = useState(false);
  const [solid, setSolid] = useState(transparencyReduced);
  // Netwend Tunnel through the system's proxy settings is on macOS only.
  const withTunnel = platform() === "macos";
  const words = trayWords();

  useEffect(() => {
    void backend.autostart().then(setAutostart, (error) => setFailure(errorMessage(error)));
  }, [backend]);

  const update = (change: Partial<AppSettings>) => onChange({ ...settings, ...change });

  async function toggleAutostart() {
    setFailure(null);
    try {
      setAutostart(await backend.setAutostart(!autostart));
    } catch (error) {
      setFailure(errorMessage(error));
    }
  }

  async function clearLog() {
    setFailure(null);
    try {
      await backend.clearOutageLog();
      setCleared(true);
    } catch (error) {
      setFailure(errorMessage(error));
    }
  }

  async function checkNow() {
    setChecking(true);
    try {
      await onCheckRelease();
    } finally {
      setChecking(false);
    }
  }

  return (
    <Page title={t("Settings")}>
      <div className="flex flex-col gap-8">
      <section>
        <SectionLabel>{t("Appearance")}</SectionLabel>
        <Panel>
          <Row label={t("Language")} hint={t("System uses Turkish when your computer is in Turkish, and English otherwise.")}>
            <Segmented<AppSettings["language"]>
              label={t("Language")}
              value={settings.language}
              onChange={(language) => update({ language })}
              options={[
                { value: "system", label: t("System") },
                { value: "en", label: "English" },
                { value: "tr", label: "Türkçe" },
              ]}
            />
          </Row>
          <Row label={t("Theme")} hint={t("System follows your computer's light or dark setting as it changes.")}>
            <Segmented<Theme>
              label={t("Theme")}
              value={settings.theme}
              onChange={(theme) => update({ theme })}
              options={[
                { value: "system", label: t("System") },
                { value: "light", label: t("Light") },
                { value: "dark", label: t("Dark") },
              ]}
            />
          </Row>
          <Row label={t("Reduce transparency")} hint={t("Makes menus, notifications, and dialogs solid.")}>
            <Switch
              checked={solid}
              label={t("Reduce transparency")}
              onChange={() => {
                reduceTransparency(!solid);
                setSolid(!solid);
              }}
            />
          </Row>
        </Panel>
      </section>

      {withTunnel && <TunnelSection backend={backend} />}

      <section>
        <SectionLabel>{t("Your router")}</SectionLabel>
        <Panel>
          <Row label={t("Router page")} hint={t("Netwend finds its address and opens it in your browser. You sign in there yourself.")}>
            <Button onClick={onRouter}>
              {t("Open page")}
              <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
            </Button>
          </Row>
        </Panel>
      </section>

      <section>
        <SectionLabel>{t("Outage log")}</SectionLabel>
        <Panel>
          <Row
            label={t("Keep a log of outages")}
            hint={t("Asks 1.1.1.1 or 8.8.8.8 for an answer every 15 seconds while Netwend runs. The log stays on this computer for 30 days.")}
          >
            <Switch checked={settings.outageLog} onChange={() => update({ outageLog: !settings.outageLog })} label={t("Keep a log of outages")} />
          </Row>
          <Row label={t("Delete the log")} hint={cleared ? t("The log is empty.") : t("Removes every outage recorded so far.")}>
            <Button variant="danger" disabled={cleared} onClick={() => (sure ? void clearLog() : setSure(true))} onBlur={() => setSure(false)}>
              {sure ? t("Delete for good?") : t("Delete")}
            </Button>
          </Row>
        </Panel>
      </section>

      <section>
        <SectionLabel>{t("Connecting a single app")}</SectionLabel>
        <Panel>
          <Choices<OpenApp>
            label={t("When you connect with one chosen app")}
            value={settings.openApp}
            onChange={(openApp) => update({ openApp })}
            options={[
              { value: "ask", label: t("Ask the next time"), hint: t("Netwend asks before it connects, and remembers your answer.") },
              { value: "open", label: t("Open it"), hint: t("One that is already open without Netwend is offered a restart.") },
              { value: "never", label: t("Don't open it"), hint: t("You open it from the Connection screen.") },
            ]}
          />
        </Panel>
      </section>

      <section>
        <SectionLabel>{t("Closing the window")}</SectionLabel>
        <Panel>
          <Choices<OnClose>
            label={t("When you close the window")}
            value={settings.onClose}
            onChange={(onClose) => update({ onClose })}
            options={[
              { value: "ask", label: t("Ask each time"), hint: t("Netwend asks which you want, and can remember it.") },
              { value: "tray", label: words.keep, hint: t("The connection stays on; the icon opens the window again or quits.") },
              { value: "quit", label: t("Quit Netwend"), hint: t("Disconnects and puts your settings back.") },
            ]}
          />
        </Panel>
      </section>

      <section>
        <SectionLabel>{t("Startup")}</SectionLabel>
        <Panel>
          <Row label={words.login} hint={words.starts}>
            <Switch checked={autostart ?? false} disabled={autostart === null} onChange={() => void toggleAutostart()} label={words.login} />
          </Row>
        </Panel>
        {failure && (
          <p role="alert" className="selectable mt-2 text-[0.75rem] text-bad">
            {fromBackend(failure)}
          </p>
        )}
      </section>

      <section>
        <SectionLabel>{t("About")}</SectionLabel>
        <Panel>
          <Row label={t("Version")} hint={releaseHint(release, checking)}>
            <span className="selectable shrink-0 tabular text-[0.8125rem] text-fg-2">v{release?.current ?? "..."}</span>
            {release?.newer ? (
              <Button variant="primary" onClick={onUpdate}>
                {t("Update to v{version}", { version: release.latest ?? "" })}
              </Button>
            ) : (
              <Button busy={checking} onClick={() => void checkNow()}>
                {t("Check now")}
              </Button>
            )}
          </Row>
          <Row label={t("Look for new versions")} hint={t("Asks GitHub when Netwend opens and every six hours. Nothing about you or this computer is sent.")}>
            <Switch checked={settings.checkUpdates} onChange={() => update({ checkUpdates: !settings.checkUpdates })} label={t("Look for new versions")} />
          </Row>
          <Row label={t("Made by")} hint="tedem - Medet Erdal">
            <Button onClick={() => void backend.openWebsite().catch(() => undefined)}>
              tedem.dev
              <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
            </Button>
          </Row>
        </Panel>
      </section>

      <Installation snapshot={snapshot} warp={warp} />

      <RemoveData backend={backend} onSnapshot={onSnapshot} onRemoved={onDataRemoved} />
      </div>
    </Page>
  );
}

/** The line under "Version": what GitHub said about the newest release. */
function releaseHint(release: ReleaseInfo | null, checking: boolean): string {
  if (checking) return t("Checking GitHub for the latest version...");
  if (!release) return t("Netwend hasn't asked GitHub for the latest version yet.");
  if (release.latest === null) return t("Latest version unknown: GitHub didn't answer, or there is no release yet.");
  if (release.newer) return t("A new version is out: v{latest}.", { latest: release.latest });
  return t("This is the latest version.");
}
