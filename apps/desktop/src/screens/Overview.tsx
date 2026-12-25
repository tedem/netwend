import clsx from "clsx";
import {
  AppWindow,
  ArrowLeftRight,
  Cloud,
  Globe,
  Info,
  Laptop,
  MessagesSquare,
  Network,
  RotateCw,
  Shuffle,
  type LucideIcon,
} from "lucide-react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState, type ReactNode } from "react";
import type { History } from "../App";
import { Signal } from "../components/Signal";
import { AnimatedNumber, Button, IconButton, Mono, SectionLabel, Sparkline, StatusDot, Tooltip } from "../components/ui";
import { enabledApps, nameList, profileSummary, tunnelAvailable, tunnelExit } from "../describe";
import { t } from "../i18n";
import { activeProfile, phaseColor, usesTunnel, viaName, type Status } from "../status";
import type { Backend, ConnectionCheck, Profile, Snapshot } from "../types";
import { palette } from "../palette";
import { APPS_PROFILE, appRoute, appsProfile, discordProfile } from "../discord";
import { AppList, Dialog, DialogActions } from "../components/AppPicker";
import { errorMessage } from "../api";

interface Props {
  snapshot: Snapshot;
  backend: Backend | null;
  onSnapshot(snapshot: Snapshot): void;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  status: Status;
  /** Discord is installed, or has a profile: only then is it offered and checked. */
  withDiscord: boolean;
  pending: boolean;
  onCheck(): void;
  /** `current` is the snapshot to judge the profile by, when it has just changed. */
  onStart(profile: string, label: string, current?: Snapshot): void;
  /** Starts Discord through its route, setting up a profile for it if needed. */
  onConnectDiscord(): void;
  onStop(): void;
  onOpenApps(): void;
}

/**
 * Overview's routes. Discord has a profile of its own; Apps is one profile
 * whose apps the user picks here. Other profiles start from Profiles.
 */
type Choice = "off" | "discord" | "apps" | "proxy" | "warp";

// Labels and hints are English here and go through `t()` where they are shown.
const choices: { choice: Choice; label: string; icon: LucideIcon; hint: string }[] = [
  { choice: "off", label: "Off", icon: ArrowLeftRight, hint: "Netwend stays out of the way. Every app connects as it normally would." },
  {
    choice: "discord",
    label: "Discord",
    icon: MessagesSquare,
    hint: "Only Discord takes the route, and Netwend opens it for you. Everything else, voice included, connects directly.",
  },
  {
    choice: "apps",
    label: "Apps",
    icon: AppWindow,
    hint: "Only the apps you choose take the route; Netwend opens them for you. Everything else connects directly.",
  },
  {
    choice: "proxy",
    label: "Proxy",
    icon: Network,
    hint: "The whole internet through Netwend Tunnel, with no apps to choose: Netwend points this computer's proxy settings at it, so browsers and apps that follow them go out through it. Voice keeps connecting directly.",
  },
  {
    choice: "warp",
    label: "WARP",
    icon: Cloud,
    hint: "Cloudflare WARP carries all of this computer's traffic, voice and video included. Turning it off puts your WARP settings back.",
  },
];

/** The profiles behind Overview's routes. */
interface Targets {
  discord: Profile | undefined;
  apps: Profile | undefined;
  proxy: Profile | undefined;
  warp: Profile | undefined;
}

/**
 * The profile behind each route. A running profile made on Profiles shows
 * under the route it is like: one for chosen apps under Apps, a
 * whole-computer one under Proxy or WARP.
 */
function targetsOf(snapshot: Snapshot, running: Profile | undefined): Targets {
  const discord = discordProfile(snapshot);
  const other = running && running.name !== discord?.name ? running : undefined;
  return {
    discord,
    apps: other?.mode === "application" ? other : appsProfile(snapshot),
    proxy:
      other?.mode === "global" && other.route !== "warp"
        ? other
        : snapshot.profiles.find((profile) => profile.mode === "global" && profile.route === "tunnel"),
    warp:
      other?.mode === "global" && other.route === "warp"
        ? other
        : snapshot.profiles.find((profile) => profile.mode === "global" && profile.route === "warp"),
  };
}

/** Which route the running profile is, if any. */
function choiceOf(running: Profile | undefined, targets: Targets): Choice | undefined {
  if (!running) return "off";
  const named = (["discord", "apps", "proxy", "warp"] as const).find((choice) => targets[choice]?.name === running.name);
  return named;
}

/** Where Overview's last chosen route is kept, so the window opens on it. */
const CHOICE_KEY = "netwend-route";

function lastChoice(): Choice | undefined {
  try {
    const saved = localStorage.getItem(CHOICE_KEY);
    return choices.find((item) => item.choice === saved)?.choice;
  } catch {
    return undefined;
  }
}

function rememberChoice(choice: Choice) {
  try {
    localStorage.setItem(CHOICE_KEY, choice);
  } catch {
    // Without storage the window opens on Off next time, which is fine.
  }
}

export function Overview(props: Props) {
  const { snapshot, backend } = props;
  const running = activeProfile(snapshot);
  const targets = targetsOf(snapshot, running);
  const live = choiceOf(running, targets);
  const [picking, setPicking] = useState<{ startAfter: boolean } | null>(null);

  // Not everyone uses Discord: It is offered only where it is there.
  const { withDiscord } = props;
  const offered = withDiscord ? choices : choices.filter((item) => item.choice !== "discord");

  // The route follows the running profile whenever that changes. With
  // nothing on, it is the route last chosen here, or Off the first time.
  const suggested = (): Choice => {
    if (live && live !== "off") return live;
    const last = lastChoice();
    return last && offered.some((item) => item.choice === last) ? last : "off";
  };
  const [choice, setChoice] = useState<Choice>(suggested);
  const [seen, setSeen] = useState({ running: running?.name, withDiscord });
  if (running?.name !== seen.running || withDiscord !== seen.withDiscord) {
    setSeen({ running: running?.name, withDiscord });
    setChoice(suggested());
  }
  const choose = (next: Choice) => {
    rememberChoice(next);
    setChoice(next);
  };

  async function saveApps(paths: string[]) {
    if (!backend) return;
    const next = targets.apps
      ? await backend.setProfileApps(targets.apps.name, paths)
      : await backend.createProfile(APPS_PROFILE, appRoute(snapshot), paths);
    props.onSnapshot(next);
    const startAfter = picking?.startAfter;
    setPicking(null);
    const profile = appsProfile(next);
    if (startAfter && profile) {
      props.onStart(profile.name, t("Opening {apps}", { apps: nameList(enabledApps(profile)) }), next);
    }
  }

  return (
    <div className="flex min-h-full flex-col gap-3 px-6 pt-4 pb-4">
      <Hero
        {...props}
        running={running}
        choice={choice}
        live={live}
        targets={targets}
        onChooseApps={() => setPicking({ startAfter: true })}
      />
      <RouteSelector
        snapshot={snapshot}
        offered={offered}
        withDiscord={withDiscord}
        choice={choice}
        live={live}
        targets={targets}
        onChoose={choose}
        onChooseApps={() => setPicking({ startAfter: false })}
      />
      <ConnectionPath
        snapshot={snapshot}
        running={running}
        check={props.check}
        checking={props.checking}
        phase={props.status.phase}
        toDiscord={withDiscord && choice === "discord"}
      />
      <Checks snapshot={snapshot} check={props.check} history={props.history} checking={props.checking} withDiscord={withDiscord} />
      {backend && (
        <AppsDialog
          backend={backend}
          open={picking !== null}
          chosen={targets.apps?.apps.map((app) => app.executable) ?? []}
          onClose={() => setPicking(null)}
          onSave={saveApps}
        />
      )}
    </div>
  );
}

/** Picks the apps of Overview's Apps route. */
function AppsDialog({
  backend,
  open,
  chosen,
  onClose,
  onSave,
}: {
  backend: Backend;
  open: boolean;
  chosen: string[];
  onClose(): void;
  onSave(paths: string[]): Promise<void>;
}) {
  const [apps, setApps] = useState<string[]>(chosen);
  const [wasOpen, setWasOpen] = useState(open);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Start from the current list each time the dialog opens.
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setApps(chosen);
      setError(null);
    }
  }

  async function save() {
    setSaving(true);
    setError(null);
    try {
      await onSave(apps);
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} title={t("Apps that take the route")} onClose={onClose}>
      <AppList backend={backend} chosen={apps} onChange={setApps} focusSearch />
      {error && <p className="selectable px-5 pb-2 text-[12.5px] text-bad">{error}</p>}
      <DialogActions note={t("Choose one or more, such as Google Chrome.")}>
        <Button variant="ghost" onClick={onClose}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" busy={saving} disabled={apps.length === 0} onClick={() => void save()}>
          {t("Save")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}

function Hero({
  snapshot,
  status,
  checking,
  pending,
  running,
  choice,
  live,
  targets,
  onCheck,
  onStart,
  onConnectDiscord,
  onStop,
  onOpenApps,
  onChooseApps,
}: Props & {
  running: Profile | undefined;
  choice: Choice;
  live: Choice | undefined;
  targets: Targets;
  onChooseApps(): void;
}) {
  const service = status.service;
  const color = phaseColor[status.phase];

  const connect = () => {
    if (choice === "discord") onConnectDiscord();
    else if (choice === "apps") {
      if (targets.apps) onStart(targets.apps.name, t("Opening {apps}", { apps: nameList(enabledApps(targets.apps)) }));
      else onChooseApps();
    } else if (choice === "proxy" && targets.proxy) onStart(targets.proxy.name, t("Starting the proxy"));
    else if (choice === "warp" && targets.warp) onStart(targets.warp.name, t("Connecting to WARP"));
  };

  let control: ReactNode;
  if (pending) {
    control = (
      <Button variant="secondary" busy>
        {status.title}
      </Button>
    );
  } else if (choice === "off") {
    control = running ? (
      <Button variant="secondary" onClick={onStop}>
        {t("Disconnect")}
      </Button>
    ) : null;
  } else if ((choice === "warp" && !snapshot.warpInstalled) || (choice === "proxy" && !tunnelAvailable(snapshot))) {
    // What WARP needs is said under the routes; here only what can be done.
    control = running ? (
      <Button variant="secondary" onClick={onStop}>
        {t("Disconnect")}
      </Button>
    ) : null;
  } else if (live === choice) {
    control = (
      <>
        {status.retry && (
          <Button variant="primary" onClick={connect}>
            {t("Connect again")}
          </Button>
        )}
        <Button variant="secondary" onClick={onStop}>
          {t("Disconnect")}
        </Button>
      </>
    );
  } else {
    control = (
      <Button variant="primary" onClick={connect}>
        {t("Connect")}
      </Button>
    );
  }

  return (
    <section
      aria-labelledby="hero-title"
      className="theme-dark flex h-[208px] shrink-0 flex-col overflow-hidden rounded-xl bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)]"
    >
      <div className="relative min-h-0 flex-1">
        <Signal phase={status.phase} scanning={checking} className="absolute inset-y-0 right-0 h-full w-[80%]" />
        {/* Fades the field into the panel so the text stays calm to read. */}
        <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,var(--color-bg-1)_20%,rgb(13_18_27/0.7)_42%,transparent_66%)]" />
        <div className="pointer-events-none absolute inset-x-0 bottom-0 h-8 bg-[linear-gradient(0deg,var(--color-bg-1),transparent)]" />

        <div className="relative px-5 pt-4">
          <div className="flex items-center gap-2" aria-live="polite">
            <StatusDot color={color} pulse={status.phase === "connected"} size={7} />
            <span className="text-[12px] font-medium" style={{ color }}>
              {status.label}
            </span>
          </div>
          <AnimatePresence mode="wait" initial={false}>
            <motion.h1
              key={status.title}
              id="hero-title"
              initial={{ opacity: 0, y: 6, filter: "blur(4px)" }}
              animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
              exit={{ opacity: 0, y: -4, filter: "blur(4px)" }}
              transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
              className="mt-2 max-w-[20ch] text-[32px] leading-[1.1] font-medium tracking-[-0.03em]"
            >
              {status.title}
            </motion.h1>
          </AnimatePresence>
          <p className="mt-2 max-w-[44ch] text-[13px] text-fg-3">{status.detail}</p>
        </div>
      </div>

      <div className="relative flex h-[52px] shrink-0 items-center justify-between gap-6 border-t border-line px-5">
        <div className="flex items-center gap-1.5">
          {control}
          {running?.mode === "application" && !pending && (
            <Button variant="ghost" onClick={onOpenApps}>
              <AppWindow className="size-3.5" aria-hidden />
              <span className="max-[920px]:sr-only">{t("Open apps")}</span>
            </Button>
          )}
          <IconButton label={t("Check again")} onClick={onCheck} disabled={checking || pending}>
            <RotateCw className={clsx("size-3.5", checking && "animate-spin")} aria-hidden />
          </IconButton>
        </div>
        <dl className="flex min-w-0 items-center gap-6 overflow-hidden">
          <Metric hideNarrow term={t("Route")} value={running ? viaName(snapshot, running) : t("Direct")} />
          <Metric
            term={status.focus === "Discord" ? "Discord" : t("Internet")}
            value={service ? (service.ok ? t("Reachable") : t("No answer")) : "—"}
            tone={service ? (service.ok ? "ok" : "bad") : undefined}
          />
          <Metric
            term={t("Response")}
            value={service?.ok && service.ms !== null ? <AnimatedNumber value={service.ms} suffix=" ms" /> : "—"}
            mono
          />
        </dl>
      </div>
    </section>
  );
}

function Metric({
  term,
  value,
  tone,
  mono,
  hideNarrow,
}: {
  term: string;
  value: ReactNode;
  tone?: "ok" | "bad";
  mono?: boolean;
  hideNarrow?: boolean;
}) {
  return (
    <div className={clsx("flex shrink-0 items-baseline gap-2", hideNarrow && "max-[1180px]:hidden")}>
      <dt className="text-[11.5px] text-fg-3">{term}</dt>
      <dd
        className={clsx(
          "max-w-44 truncate text-[13px]",
          mono && "font-mono tabular",
          tone === "ok" ? "text-ok" : tone === "bad" ? "text-bad" : "text-fg",
        )}
      >
        {value}
      </dd>
    </div>
  );
}

function RouteSelector({
  snapshot,
  offered,
  withDiscord,
  choice,
  live,
  targets,
  onChoose,
  onChooseApps,
}: {
  snapshot: Snapshot;
  offered: typeof choices;
  withDiscord: boolean;
  choice: Choice;
  live: Choice | undefined;
  targets: Targets;
  onChoose(choice: Choice): void;
  onChooseApps(): void;
}) {
  const hint = offered.find((item) => item.choice === choice)?.hint;
  const profile = choice === "off" ? undefined : targets[choice];
  let summary: string;
  if (choice === "off") summary = t("Every app connects directly. Netwend changes nothing.");
  else if (choice === "warp" && !snapshot.warpInstalled)
    summary = withDiscord
      ? t("You can turn this on once Cloudflare WARP is installed. Discord and Apps work without it, through Netwend Tunnel.")
      : t("You can turn this on once Cloudflare WARP is installed. Apps works without it, through Netwend Tunnel.");
  else if (profile) summary = profileSummary(profile, snapshot);
  else if (choice === "discord") summary = t("Netwend adds a profile for Discord and opens Discord through it.");
  else if (choice === "apps") summary = t("Choose one or more apps, such as Google Chrome. Only they take the route.");
  else summary = t("Not available yet.");

  return (
    <section aria-labelledby="route-label" className="shrink-0">
      <SectionLabel>
        <span id="route-label">{t("Route")}</span>
      </SectionLabel>
      <div role="radiogroup" aria-labelledby="route-label" className="flex gap-1 rounded-lg bg-bg-1 p-1 shadow-[inset_0_0_0_1px_var(--color-line)]">
        {offered.map(({ choice: item, label, icon: Icon }, index) => {
          const on = choice === item;
          return (
            <button
              key={item}
              role="radio"
              aria-checked={on}
              onClick={() => onChoose(item)}
              onKeyDown={(event) => {
                const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
                if (!step) return;
                event.preventDefault();
                const next = (index + step + offered.length) % offered.length;
                onChoose(offered[next].choice);
                event.currentTarget.parentElement?.querySelectorAll("button")[next]?.focus();
              }}
              tabIndex={on ? 0 : -1}
              className={clsx(
                "relative flex h-9 flex-1 items-center justify-center gap-2 rounded-md text-[13px] transition-colors duration-150",
                on ? "text-fg" : "text-fg-2 hover:text-fg",
              )}
            >
              {on && (
                <motion.span
                  layoutId="route-on"
                  className="absolute inset-0 rounded-md bg-bg-3 shadow-[inset_0_1px_0_rgb(255_255_255/0.06),inset_0_0_0_1px_var(--color-line-2),0_1px_2px_rgb(0_0_0/0.4)]"
                  transition={{ type: "spring", stiffness: 520, damping: 40 }}
                />
              )}
              <Icon className={clsx("relative size-4", on ? "text-accent" : "text-fg-3")} strokeWidth={1.75} aria-hidden />
              <span className="relative">{t(label)}</span>
              {live === item && (
                <span className="relative">
                  <StatusDot color={palette.ok} size={5} />
                  <span className="sr-only">{t("(on now)")}</span>
                </span>
              )}
            </button>
          );
        })}
      </div>
      <div className="mt-1.5 flex min-h-6 items-center gap-2 text-[12.5px] leading-snug text-fg-3">
        <span>{summary}</span>
        {choice === "apps" && (
          <button type="button" onClick={onChooseApps} className="shrink-0 text-accent hover:underline">
            {targets.apps ? t("Change apps") : t("Choose apps")}
          </button>
        )}
        {hint && (
          <Tooltip text={t(hint)}>
            <span tabIndex={0} className="grid size-4 shrink-0 place-items-center rounded-full text-fg-3 hover:text-fg-2" aria-label={t("More about this route")}>
              <Info className="size-3.5" aria-hidden />
            </span>
          </Tooltip>
        )}
      </div>
    </section>
  );
}

function ConnectionPath({
  snapshot,
  running,
  check,
  checking,
  phase,
  toDiscord,
}: {
  snapshot: Snapshot;
  running: Profile | undefined;
  check: ConnectionCheck | null;
  checking: boolean;
  phase: Status["phase"];
  /** The Discord route is chosen: the path ends at Discord, not the wider internet. */
  toDiscord: boolean;
}) {
  // Where the path ends: Discord on its own route, the wider internet otherwise.
  const end = toDiscord
    ? { name: "Discord", label: "Discord", icon: MessagesSquare }
    : { name: "Internet", label: t("Internet"), icon: Globe };
  const target = check?.targets.find((item) => item.name === end.name);
  const middle: { label: string; icon: LucideIcon; sub?: string } | null = !running
    ? null
    : running.route === "warp"
      ? usesTunnel(snapshot, running)
        ? { label: t("Netwend Tunnel"), icon: Cloud, sub: tunnelExit(snapshot) }
        : { label: "WARP", icon: Cloud, sub: running.mode === "application" ? t("local proxy") : t("whole computer") }
      : { label: t("Proxy"), icon: Shuffle, sub: snapshot.engine.state === "running" ? snapshot.engine.proxy : undefined };
  const source =
    running?.mode === "application"
      ? { label: nameList(enabledApps(running)), icon: AppWindow }
      : { label: t("This computer"), icon: Laptop };

  const reach = target ? (target.ok ? "ok" : "bad") : "unknown";
  const lineColor = phase === "idle" && reach !== "bad" ? "var(--color-line-2)" : reach === "ok" ? palette.ok : reach === "bad" ? palette.bad : "var(--color-line-2)";

  return (
    <section aria-label={t("Connection path")} className="shrink-0">
      <SectionLabel>{t("Path")}</SectionLabel>
      <div className="flex h-10 items-center px-1">
        <PathNode icon={source.icon} label={source.label} />
        <PathLine
          color={running ? palette.accent : lineColor}
          pulse={checking}
          flowing={Boolean(running) && phase === "connected"}
        />
        {middle && (
          <>
            <PathNode icon={middle.icon} label={middle.label} sub={middle.sub} accent />
            <PathLine
              color={lineColor}
              broken={reach === "bad"}
              pulse={checking}
              flowing={reach === "ok" && phase === "connected"}
              delay={0.5}
            />
          </>
        )}
        <PathNode icon={end.icon} label={end.label} sub={target?.host} state={reach} />
      </div>
    </section>
  );
}

function PathNode({
  icon: Icon,
  label,
  sub,
  accent,
  state,
}: {
  icon: LucideIcon;
  label: string;
  sub?: string;
  accent?: boolean;
  state?: "ok" | "bad" | "unknown";
}) {
  return (
    <div className="flex shrink-0 items-center gap-2.5">
      <span
        className={clsx(
          "grid size-8 place-items-center rounded-lg bg-bg-2 shadow-[inset_0_0_0_1px_var(--color-line)]",
          accent ? "text-accent" : state === "ok" ? "text-ok" : state === "bad" ? "text-bad" : "text-fg-2",
        )}
      >
        <Icon className="size-4" strokeWidth={1.75} aria-hidden />
      </span>
      <span className="flex max-w-40 flex-col leading-tight">
        <span className="truncate text-[13px]">{label}</span>
        {sub && <span className="truncate font-mono text-[11px] text-fg-3">{sub}</span>}
      </span>
    </div>
  );
}

/**
 * A stretch of the path, drawn as a fiber: a fine core with a soft glow.
 * While traffic flows, pulses of light run along it; during a check a
 * brighter pulse in iris does.
 */
function PathLine({
  color,
  broken = false,
  pulse,
  flowing = false,
  delay = 0,
}: {
  color: string;
  broken?: boolean;
  pulse: boolean;
  flowing?: boolean;
  delay?: number;
}) {
  const still = useReducedMotion();
  const light = pulse ? palette.accent : color;
  return (
    <div className="relative mx-4 h-[3px] min-w-8 flex-1">
      <span
        className="absolute inset-x-0 top-1/2 h-px -translate-y-1/2 transition-colors duration-500"
        style={
          broken
            ? { backgroundImage: `repeating-linear-gradient(90deg, ${color} 0 6px, transparent 6px 11px)` }
            : { background: color, boxShadow: flowing ? `0 0 6px ${color}` : undefined, opacity: flowing ? 0.55 : 0.9 }
        }
      />
      {(pulse || flowing) && !broken && !still && (
        <span className="absolute inset-0 overflow-hidden">
          {[0, 1].map((index) => (
            <span
              key={`${pulse}${index}`}
              className="fibre-pulse absolute top-0 h-[3px] w-14 rounded-full"
              style={{
                background: `linear-gradient(90deg, transparent, ${light} 70%, #f4f7ff)`,
                boxShadow: `0 0 8px ${light}`,
                animationDuration: pulse ? "1.1s" : "2.4s",
                animationDelay: `${delay + index * (pulse ? 0.55 : 1.2)}s`,
                animationTimingFunction: pulse ? "ease-in-out" : "linear",
              }}
            />
          ))}
        </span>
      )}
    </div>
  );
}

const serviceIcons: Record<string, LucideIcon> = { Discord: MessagesSquare, Internet: Globe };

function Checks({
  snapshot,
  check,
  history,
  checking,
  withDiscord,
}: {
  snapshot: Snapshot;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  withDiscord: boolean;
}) {
  const { engine } = snapshot;
  const running = activeProfile(snapshot);
  const rows: Row[] = [];

  if (check) {
    // The wider internet first: Netwend is about the whole connection, Discord is one service.
    const targets = check.targets
      .filter((target) => withDiscord || target.name !== "Discord")
      .sort((a, b) => Number(b.name === "Internet") - Number(a.name === "Internet"));
    for (const target of targets) {
      rows.push({
        icon: serviceIcons[target.name] ?? Globe,
        name: target.name,
        host: target.host,
        state: target.ok ? "ok" : "bad",
        value: target.ok && target.ms !== null ? <AnimatedNumber value={target.ms} suffix=" ms" /> : (target.error ? t(target.error) : t("No answer")),
        history: history[target.name] ?? [],
      });
    }
  } else {
    rows.push({ icon: Globe, name: "Internet", host: "www.cloudflare.com", state: "wait", value: t("Checking") });
    if (withDiscord) rows.push({ icon: MessagesSquare, name: "Discord", host: "discord.com", state: "wait", value: t("Checking") });
  }
  const tunnel = check?.warp?.mode === "built-in";
  if (check?.warp) {
    rows.push({
      icon: Cloud,
      name: tunnel ? "Netwend Tunnel" : "WARP",
      host: tunnel ? t("via Cloudflare WARP") : (check.warp.mode ?? ""),
      state: check.warp.connected ? "ok" : "off",
      value: t(check.warp.status),
    });
  } else if (!snapshot.warpInstalled && !snapshot.warpBuiltin) {
    rows.push({ icon: Cloud, name: "WARP", host: "", state: "off", value: t("Not installed") });
  }
  if (engine.state === "running" && engine.proxy) {
    const warp = running?.route === "warp";
    // The user's own way out runs in place of WARP for chosen apps.
    const own = tunnel || (warp && snapshot.tunnelProvider !== "warp" && running?.mode === "application");
    rows.push({
      icon: Shuffle,
      name: own ? "Tunnel proxy" : warp ? "WARP proxy" : "Proxy",
      // Netwend Tunnel serves HTTP; the WARP app's proxy SOCKS5.
      host: `${warp && !own ? "socks5" : "http"}://${engine.proxy}`,
      state: "ok",
      value: t("Listening"),
    });
  }

  return (
    <section aria-labelledby="checks-label" className="min-h-0">
      <SectionLabel aside={<Checked at={check?.checkedAt} checking={checking} />}>
        <span id="checks-label">{t("Connectivity")}</span>
      </SectionLabel>
      <ul className={clsx("transition-opacity duration-300", checking && "opacity-60")}>
        {rows.map((row) => (
          <CheckRow key={row.name} {...row} />
        ))}
      </ul>
    </section>
  );
}

interface Row {
  icon: LucideIcon;
  name: string;
  host: string;
  state: "ok" | "bad" | "off" | "wait";
  value: ReactNode;
  history?: (number | null)[];
}

const stateColor = { ok: palette.ok, bad: palette.bad, off: palette.fg3, wait: palette.warn };

function CheckRow({ icon: Icon, name, host, state, value, history }: Row) {
  return (
    <li className="flex h-8 items-center gap-3 border-t border-line first:border-t-0">
      <Icon className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} aria-hidden />
      <span className="w-24 shrink-0 text-[13px]">{t(name)}</span>
      <Mono className="min-w-0 flex-1 truncate text-fg-3">{host}</Mono>
      {history && history.length > 1 && <Sparkline values={history} color={stateColor[state]} />}
      <span className={clsx("w-40 shrink-0 truncate text-right font-mono text-[12px] tabular", state === "bad" ? "text-bad" : "text-fg-2")}>
        {value}
      </span>
      <StatusDot color={stateColor[state]} size={6} />
    </li>
  );
}

/** "Checked 12s ago", kept current. */
function Checked({ at, checking }: { at?: number; checking: boolean }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 5000);
    return () => window.clearInterval(timer);
  }, []);
  if (checking) return <span className="text-[11px] text-accent">{t("Checking")}</span>;
  if (!at) return null;
  const seconds = Math.max(0, Math.round((now - at) / 1000));
  return (
    <span className="font-mono text-[11px] text-fg-3 tabular">
      {seconds < 5 ? t("just now") : seconds < 60 ? t("{count}s ago", { count: seconds }) : t("{count}m ago", { count: Math.round(seconds / 60) })}
    </span>
  );
}
