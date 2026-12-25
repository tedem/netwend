import clsx from "clsx";
import { Check, ExternalLink, Monitor as SystemIcon, Moon, Sun } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useState, type ReactNode } from "react";
import { errorMessage } from "../api";
import { Button, PageHeader, SectionLabel } from "../components/ui";
import { t } from "../i18n";
import type { AppSettings, Backend, Grain, OnClose, OwnProxy, ReleaseInfo, Theme, TunnelProvider, TunnelSettings } from "../types";

/** On a Mac the icon lives in the menu bar while the window is closed; elsewhere, in the notification area. */
const isMac = navigator.userAgent.includes("Mac");

export function Settings({
  backend,
  settings,
  release,
  onChange,
  onCheckRelease,
  onUpdate,
}: {
  backend: Backend;
  settings: AppSettings;
  release: ReleaseInfo | null;
  onChange(settings: AppSettings): void;
  onCheckRelease(): void;
  onUpdate(): void;
}) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    void backend.autostart().then(setAutostart, (error) => setFailure(errorMessage(error)));
    onCheckRelease();
  }, []);

  const update = (change: Partial<AppSettings>) => onChange({ ...settings, ...change });

  async function toggleAutostart() {
    setFailure(null);
    try {
      setAutostart(await backend.setAutostart(!autostart));
    } catch (error) {
      setFailure(errorMessage(error));
    }
  }

  return (
    <div className="flex flex-col gap-7 px-6 pt-5 pb-8">
      <PageHeader title={t("Settings")} description={t("How Netwend looks, where Netwend Tunnel goes out, and how it starts and closes.")} />

      <section>
        <SectionLabel>{t("Appearance")}</SectionLabel>
        <Panel>
          <Row label={t("Language")} hint={t("System uses Turkish when your computer is in Turkish, and English otherwise.")}>
            <Segmented<AppSettings["language"]>
              label={t("Language")}
              value={settings.language}
              onChange={(language) => update({ language })}
              options={[
                { value: "system", label: t("System"), icon: SystemIcon },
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
                { value: "system", label: t("System"), icon: SystemIcon },
                { value: "light", label: t("Light"), icon: Sun },
                { value: "dark", label: t("Dark"), icon: Moon },
              ]}
            />
          </Row>
          <Row label={t("Texture")} hint={t("A fine grain, like a matte surface.")}>
            <Segmented<Grain>
              label={t("Texture")}
              value={settings.grain}
              onChange={(grain) => update({ grain })}
              options={[
                { value: "window", label: t("Whole window") },
                { value: "sidebar", label: t("Sidebar only") },
                { value: "off", label: t("Off") },
              ]}
            />
          </Row>
          <AnimatePresence initial={false}>
            {settings.grain !== "off" && (
              <motion.div
                initial={{ height: 0, opacity: 0 }}
                animate={{ height: "auto", opacity: 1 }}
                exit={{ height: 0, opacity: 0 }}
                transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
                className="overflow-hidden"
              >
                <Row label={t("Texture strength")} hint={t("From barely there to clearly grainy.")}>
                  <Strength value={settings.grainStrength} onChange={(grainStrength) => update({ grainStrength })} />
                </Row>
              </motion.div>
            )}
          </AnimatePresence>
        </Panel>
      </section>

      {isMac && <TunnelSection backend={backend} />}

      <section>
        <SectionLabel>{t("Closing the window")}</SectionLabel>
        <Panel>
          <Choices<OnClose>
            label={t("When you close the window")}
            value={settings.onClose}
            onChange={(onClose) => update({ onClose })}
            options={[
              { value: "ask", label: t("Ask each time"), hint: t("Netwend asks which you want, and can remember it.") },
              {
                value: "tray",
                label: isMac ? t("Keep running in the menu bar") : t("Keep running in the notification area"),
                hint: t("A running profile keeps working; the icon opens the window again or quits."),
              },
              { value: "quit", label: t("Quit Netwend"), hint: t("Stops a running profile and puts your settings back.") },
            ]}
          />
        </Panel>
      </section>

      <section>
        <SectionLabel>{t("Startup")}</SectionLabel>
        <Panel>
          <Row
            label={isMac ? t("Open when you log in") : t("Open when you sign in")}
            hint={isMac ? t("Starts in the menu bar, without the window.") : t("Starts in the notification area, without the window.")}
          >
            <Switch checked={autostart ?? false} disabled={autostart === null} onChange={() => void toggleAutostart()} label={t("Open at login")} />
          </Row>
        </Panel>
        {failure && <p className="selectable mt-2 font-mono text-[12px] text-bad">{failure}</p>}
      </section>

      <section>
        <SectionLabel>{t("About")}</SectionLabel>
        <Panel>
          <Row label={t("Version")} hint={releaseHint(release)}>
            {release?.newer ? (
              <button
                type="button"
                onClick={onUpdate}
                className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-accent px-3 text-[12.5px] font-medium text-white transition-colors hover:bg-accent-hi"
              >
                {t("Update to v{version}", { version: release.latest ?? "" })}
              </button>
            ) : (
              <span className="shrink-0 font-mono text-[12.5px] text-fg-2">v{release?.current ?? "..."}</span>
            )}
          </Row>
          <Row label={t("Look for new versions")} hint={t("Asks GitHub when Netwend opens and every six hours. Nothing about you or this computer is sent.")}>
            <Switch checked={settings.checkUpdates} onChange={() => update({ checkUpdates: !settings.checkUpdates })} label={t("Look for new versions")} />
          </Row>
          <Row label={t("Made by")} hint="tedem - Medet Erdal">
            <button
              type="button"
              onClick={() => void backend.openWebsite().catch(() => undefined)}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-bg-2 px-3 text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] transition-colors hover:bg-bg-3"
            >
              tedem.dev
              <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
            </button>
          </Row>
        </Panel>
      </section>
    </div>
  );
}

/** The line under "Version": what GitHub said about the newest release. */
function releaseHint(release: ReleaseInfo | null): string {
  if (!release) return t("Checking GitHub for the latest version...");
  if (release.latest === null) return t("Installed: v{current}. Latest version unknown.", { current: release.current });
  if (release.newer) return t("Installed: v{current}. A new version is out: v{latest}.", { current: release.current, latest: release.latest });
  return t("Installed: v{current}. This is the latest version.", { current: release.current });
}

const NO_PROXY: OwnProxy = { scheme: "socks5", server: "", username: "", password: "" };

const field =
  "h-8 w-full rounded-md bg-bg-2 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:font-sans placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]";

/**
 * Where Netwend Tunnel goes out: Cloudflare's WARP network, or the user's
 * own proxy or WireGuard server. Discord, Apps, and Proxy all use it.
 */
function TunnelSection({ backend }: { backend: Backend }) {
  const [saved, setSaved] = useState<TunnelSettings | null>(null);
  const [choice, setChoice] = useState<TunnelProvider>("warp");
  const [proxy, setProxy] = useState<OwnProxy>(NO_PROXY);
  const [wireguard, setWireguard] = useState("");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  function show(settings: TunnelSettings) {
    setSaved(settings);
    setChoice(settings.provider);
    setProxy(settings.proxy ?? NO_PROXY);
    setWireguard("");
  }

  useEffect(() => {
    void backend.tunnelSettings().then(show, (error) => setFailure(errorMessage(error)));
  }, []);

  async function save(provider: TunnelProvider) {
    setBusy(true);
    setFailure(null);
    setDone(false);
    try {
      show(
        await backend.setTunnel(
          provider,
          provider === "proxy" ? { ...proxy, server: proxy.server.trim(), username: proxy.username.trim() } : null,
          provider === "wireguard" && wireguard.trim() ? wireguard : null,
        ),
      );
      setDone(true);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function forgetWireguard() {
    setBusy(true);
    setFailure(null);
    setDone(false);
    try {
      show(await backend.removeWireguard());
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  function choose(provider: TunnelProvider) {
    setChoice(provider);
    setFailure(null);
    setDone(false);
    // WARP needs nothing typed, so it applies at once.
    if (provider === "warp" && saved?.provider !== "warp") void save("warp");
  }

  const set = (change: Partial<OwnProxy>) => {
    setDone(false);
    setProxy((current) => ({ ...current, ...change }));
  };
  const proxyChanged =
    saved?.provider !== "proxy" || JSON.stringify(proxy) !== JSON.stringify(saved.proxy ?? NO_PROXY);
  const wireguardReady = wireguard.trim() !== "" || (saved?.wireguard ?? false);
  const wireguardChanged = saved?.provider !== "wireguard" || wireguard.trim() !== "";

  return (
    <section>
      <SectionLabel>{t("Netwend Tunnel")}</SectionLabel>
      <Panel>
        <Choices<TunnelProvider>
          label={t("Where Netwend Tunnel goes out")}
          value={choice}
          onChange={choose}
          options={[
            {
              value: "warp",
              label: "Cloudflare WARP",
              hint: t("Cloudflare's network, free. The first connection registers with Cloudflare, which accepts its terms."),
            },
            { value: "proxy", label: t("Your own proxy"), hint: t("A SOCKS5 or HTTP proxy you run or pay for.") },
            {
              value: "wireguard",
              label: t("Your own WireGuard server"),
              hint: saved?.wireguardAvailable === false
                ? t("This build of Netwend can't connect to WireGuard.")
                : t("From your VPN provider or your own server: its configuration file, as WireGuard apps take it."),
            },
          ]}
        />

        {choice === "proxy" && (
          <div className="flex flex-col gap-3 py-3">
            <div className="flex items-center gap-3">
              <Segmented<OwnProxy["scheme"]>
                label={t("Proxy type")}
                value={proxy.scheme}
                onChange={(scheme) => set({ scheme })}
                options={[
                  { value: "socks5", label: "SOCKS5" },
                  { value: "http", label: "HTTP" },
                ]}
              />
              <input
                value={proxy.server}
                onChange={(event) => set({ server: event.target.value })}
                placeholder={t("Server and port, such as proxy.example.com:1080")}
                aria-label={t("Proxy server")}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                className={field}
              />
            </div>
            <div className="flex gap-3">
              <input
                value={proxy.username}
                onChange={(event) => set({ username: event.target.value })}
                placeholder={t("Username, if it asks for one")}
                aria-label={t("Username")}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                autoComplete="off"
                className={field}
              />
              <input
                type="password"
                value={proxy.password}
                onChange={(event) => set({ password: event.target.value })}
                placeholder={t("Password")}
                aria-label={t("Password")}
                autoComplete="off"
                className={field}
              />
            </div>
            <div className="flex items-center gap-3">
              <p className="flex-1 text-[12px] text-fg-3">
                {t("Netwend keeps these in its settings file on this computer, and connects to the proxy for you; apps only see Netwend.")}
              </p>
              <Button variant="primary" busy={busy} disabled={!proxy.server.trim() || !proxyChanged} onClick={() => void save("proxy")}>
                {t("Use this proxy")}
              </Button>
            </div>
          </div>
        )}

        {choice === "wireguard" && saved?.wireguardAvailable !== false && (
          <div className="flex flex-col gap-3 py-3">
            <textarea
              value={wireguard}
              onChange={(event) => {
                setDone(false);
                setWireguard(event.target.value);
              }}
              placeholder={
                saved?.wireguard
                  ? t("A configuration is kept. Paste another to replace it.")
                  : "[Interface]\nPrivateKey = ...\nAddress = ...\n\n[Peer]\nPublicKey = ...\nEndpoint = ..."
              }
              aria-label={t("WireGuard configuration")}
              spellCheck={false}
              autoCapitalize="off"
              autoCorrect="off"
              rows={7}
              className={clsx(field, "h-auto resize-none py-2 leading-relaxed")}
            />
            <div className="flex items-center gap-3">
              <p className="flex-1 text-[12px] text-fg-3">
                {t("Kept in Netwend's data folder, readable only by your user. Only Netwend's own connections use it; WireGuard isn't installed on this computer.")}
              </p>
              {saved?.wireguard && (
                <Button variant="danger" disabled={busy} onClick={() => void forgetWireguard()}>
                  {t("Remove")}
                </Button>
              )}
              <Button variant="primary" busy={busy} disabled={!wireguardReady || !wireguardChanged} onClick={() => void save("wireguard")}>
                {t("Use WireGuard")}
              </Button>
            </div>
          </div>
        )}

        <p className="py-3 text-[12px] text-fg-3">
          {t("Discord, Apps, and Proxy on the Overview go through it. A route that is on keeps its way until you connect again.")}
        </p>
      </Panel>
      {failure && <p className="selectable mt-2 font-mono text-[12px] text-bad">{failure}</p>}
      {done && !failure && (
        <p className="mt-2 flex items-center gap-1.5 text-[12px] text-fg-2">
          <Check className="size-3.5 text-ok" aria-hidden />
          {t("Saved.")}
        </p>
      )}
    </section>
  );
}

function Panel({ children }: { children: ReactNode }) {
  return (
    <div className="rounded-xl bg-bg-1 px-4 shadow-[inset_0_0_0_1px_var(--color-line)] [&>*+*]:border-t [&>*+*]:border-line">
      {children}
    </div>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex min-h-14 items-center gap-6 py-3">
      <div className="min-w-0 flex-1">
        <p className="text-[13px] text-fg">{label}</p>
        {hint && <p className="mt-0.5 text-[12px] text-fg-3">{hint}</p>}
      </div>
      {children}
    </div>
  );
}

function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; icon?: typeof Sun }[];
  onChange(value: T): void;
}) {
  const id = useId();
  return (
    <div role="radiogroup" aria-label={label} className="flex shrink-0 rounded-lg bg-bg-2 p-0.5 shadow-[inset_0_0_0_1px_var(--color-line)]">
      {options.map(({ value: option, label: text, icon: Icon }) => {
        const on = option === value;
        return (
          <button
            key={option}
            role="radio"
            aria-checked={on}
            onClick={() => onChange(option)}
            className={clsx(
              "relative flex h-7 items-center gap-1.5 rounded-md px-3 text-[12.5px] transition-colors",
              on ? "text-fg" : "text-fg-3 hover:text-fg-2",
            )}
          >
            {on && (
              <motion.span
                layoutId={`segment-${id}`}
                className="absolute inset-0 rounded-md bg-bg-4 shadow-[inset_0_0_0_1px_var(--color-line-2)]"
                transition={{ type: "spring", stiffness: 520, damping: 42 }}
              />
            )}
            {Icon && <Icon className="relative size-3.5" strokeWidth={1.75} aria-hidden />}
            <span className="relative">{text}</span>
          </button>
        );
      })}
    </div>
  );
}

function Choices<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; hint: string }[];
  onChange(value: T): void;
}) {
  return (
    <div role="radiogroup" aria-label={label} className="py-1.5">
      {options.map((option) => {
        const on = option.value === value;
        return (
          <button
            key={option.value}
            role="radio"
            aria-checked={on}
            onClick={() => onChange(option.value)}
            className="group flex w-full items-start gap-3 rounded-md py-2 text-left"
          >
            <span
              className={clsx(
                "mt-0.5 grid size-4 shrink-0 place-items-center rounded-full transition-colors",
                on ? "bg-accent" : "shadow-[inset_0_0_0_1.5px_var(--color-fg-3)] group-hover:shadow-[inset_0_0_0_1.5px_var(--color-fg-2)]",
              )}
              aria-hidden
            >
              {on && <span className="size-1.5 rounded-full bg-bg-0" />}
            </span>
            <span>
              <span className={clsx("block text-[13px]", on ? "text-fg" : "text-fg-2")}>{option.label}</span>
              <span className="block text-[12px] text-fg-3">{option.hint}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

const STEPS = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];

/** Texture strength in steps of ten, with a notch and number at each. */
function Strength({ value, onChange }: { value: number; onChange(value: number): void }) {
  const current = Math.min(100, Math.max(10, Math.round(value / 10) * 10));
  const at = (step: number) => ((step - 10) / 90) * 100;
  return (
    <div className="w-[312px] shrink-0 px-1.5">
      <div className="relative">
        <input
          type="range"
          min={10}
          max={100}
          step={10}
          value={current}
          aria-label={t("Texture strength")}
          aria-valuetext={t("{value}%", { value: current })}
          onChange={(event) => onChange(Number(event.target.value))}
          className="strength relative z-[1] h-5 w-full"
          style={{ "--fill": `${at(current)}%` } as React.CSSProperties}
        />
        {/* Notches sit under the track, inset by half the thumb so they line up with its stops. */}
        <div className="pointer-events-none absolute inset-x-2 top-1/2 h-0" aria-hidden>
          {STEPS.map((step) => (
            <span
              key={step}
              className={clsx("absolute top-[5px] h-1.5 w-px -translate-x-1/2", step <= current ? "bg-accent" : "bg-fg-3/50")}
              style={{ left: `${at(step)}%` }}
            />
          ))}
        </div>
      </div>
      <div className="relative mx-2 mt-1.5 h-3.5" aria-hidden>
        {STEPS.map((step) => (
          <button
            key={step}
            type="button"
            tabIndex={-1}
            onClick={() => onChange(step)}
            className={clsx(
              "absolute -translate-x-1/2 font-mono text-[10.5px] leading-none tabular transition-colors",
              step === current ? "text-fg" : "text-fg-3 hover:text-fg-2",
            )}
            style={{ left: `${at(step)}%` }}
          >
            {step}
          </button>
        ))}
      </div>
    </div>
  );
}

function Switch({ checked, disabled, onChange, label }: { checked: boolean; disabled?: boolean; onChange(): void; label: string }) {
  return (
    <button
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className={clsx(
        "relative h-[22px] w-[38px] shrink-0 rounded-full transition-colors disabled:opacity-50",
        checked ? "bg-accent" : "bg-bg-4 shadow-[inset_0_0_0_1px_var(--color-line-2)]",
      )}
    >
      <motion.span
        className="absolute top-[3px] left-[3px] size-4 rounded-full bg-white shadow-[0_1px_2px_rgb(0_0_0/0.3)]"
        animate={{ x: checked ? 16 : 0 }}
        transition={{ type: "spring", stiffness: 600, damping: 36 }}
      />
    </button>
  );
}

/**
 * Asked when the close button is pressed and the settings say to ask: keep
 * Netwend running in the menu bar, or quit. The answer can be remembered.
 */
export function CloseDialog({
  open,
  onAnswer,
  onCancel,
}: {
  open: boolean;
  onAnswer(quit: boolean, remember: boolean): void;
  onCancel(): void;
}) {
  const [remember, setRemember] = useState(false);

  useEffect(() => {
    if (!open) return;
    setRemember(false);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onClick={onCancel}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="close-title"
            aria-describedby="close-text"
            className="w-full max-w-[380px] rounded-xl bg-bg-2 p-5 shadow-[inset_0_0_0_1px_var(--color-line-2),0_24px_60px_rgb(0_0_0/0.45)]"
            initial={{ opacity: 0, y: 8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.98 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="close-title" className="text-[15px] font-medium tracking-[-0.01em]">
              {t("Keep Netwend running?")}
            </h2>
            <p id="close-text" className="mt-1.5 text-[12.5px] leading-relaxed text-fg-2">
              {isMac
                ? t("In the menu bar, a running profile keeps working, and the icon brings the window back. Quitting stops it and puts your settings back.")
                : t("In the notification area, a running profile keeps working, and the icon brings the window back. Quitting stops it and puts your settings back.")}
            </p>
            <label className="mt-4 flex items-center gap-2 text-[12.5px] text-fg-2">
              <button
                role="checkbox"
                aria-checked={remember}
                onClick={() => setRemember(!remember)}
                className={clsx(
                  "grid size-4 place-items-center rounded-[4px] transition-colors",
                  remember ? "bg-accent text-bg-0" : "shadow-[inset_0_0_0_1.5px_var(--color-fg-3)]",
                )}
              >
                {remember && <Check className="size-3" strokeWidth={3} aria-hidden />}
              </button>
              {t("Remember my choice; change it in Settings")}
            </label>
            <div className="mt-5 flex justify-end gap-2">
              <Button onClick={() => onAnswer(true, remember)}>{t("Quit")}</Button>
              <Button variant="primary" autoFocus onClick={() => onAnswer(false, remember)}>
                {t("Keep running")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/**
 * Asked when Netwend is quit while apps are open through its route: They
 * can't connect once it is gone, so they can be restarted without it first.
 */
export function QuitDialog({
  apps,
  busy,
  onAnswer,
  onCancel,
}: {
  apps: string[] | null;
  busy: boolean;
  onAnswer(restart: boolean): void;
  onCancel(): void;
}) {
  useEffect(() => {
    if (!apps) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [apps]);

  return (
    <AnimatePresence>
      {apps && (
        <motion.div
          className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onClick={onCancel}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="quit-title"
            aria-describedby="quit-text"
            className="w-full max-w-[400px] rounded-xl bg-bg-2 p-5 shadow-[inset_0_0_0_1px_var(--color-line-2),0_24px_60px_rgb(0_0_0/0.45)]"
            initial={{ opacity: 0, y: 8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.98 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="quit-title" className="text-[15px] font-medium tracking-[-0.01em]">
              {t("Restart {apps} before quitting?", { apps: apps.join(", ") })}
            </h2>
            <p id="quit-text" className="mt-1.5 text-[12.5px] leading-relaxed text-fg-2">
              {t("It's open through Netwend and can't connect once Netwend quits. Restarting closes it and opens it again without Netwend.")}
            </p>
            <div className="mt-5 flex flex-wrap justify-end gap-2">
              <Button disabled={busy} onClick={onCancel}>
                {t("Cancel")}
              </Button>
              <Button disabled={busy} onClick={() => onAnswer(false)}>
                {t("Quit without restarting")}
              </Button>
              <Button variant="primary" autoFocus disabled={busy} onClick={() => onAnswer(true)}>
                {t("Restart and quit")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
