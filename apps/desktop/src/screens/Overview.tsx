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
import { enabledApps, nameList, profileSummary } from "../describe";
import { t } from "../i18n";
import { activeProfile, phaseColor, type Status } from "../status";
import type { ConnectionCheck, Profile, Snapshot } from "../types";
import { palette } from "../palette";

interface Props {
  snapshot: Snapshot;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  status: Status;
  pending: boolean;
  onCheck(): void;
  onStart(profile: string, label: string): void;
  onStop(): void;
  onOpenApps(): void;
}

type Kind = "direct" | "proxy" | "warp" | "apps";

// Labels and hints are English here and go through `t()` where they are shown.
const kinds: { kind: Kind; label: string; icon: LucideIcon; hint: string }[] = [
  { kind: "direct", label: "Direct", icon: ArrowLeftRight, hint: "Netwend stays out of the way. Every app connects as it normally would." },
  {
    kind: "proxy",
    label: "Proxy",
    icon: Network,
    hint: "A local proxy on this Mac. Only apps set to use it go through it, and it carries TCP only, so no voice.",
  },
  {
    kind: "warp",
    label: "WARP",
    icon: Cloud,
    hint: "Cloudflare WARP carries all of this Mac's traffic, voice and video included. Turning it off puts your WARP settings back.",
  },
  {
    kind: "apps",
    label: "Apps",
    icon: AppWindow,
    hint: "Only the apps in the profile take the route; Netwend opens them for you. Everything else connects directly.",
  },
];

function kindOf(profile: Profile): Kind {
  if (profile.mode === "direct") return "direct";
  if (profile.mode === "application") return "apps";
  return profile.route === "warp" ? "warp" : "proxy";
}

function connectLabel(profile: Profile): string {
  if (profile.mode === "application") return t("Opening {apps}", { apps: nameList(enabledApps(profile)) });
  return profile.route === "warp" ? t("Connecting to WARP") : t("Starting the proxy");
}

export function Overview(props: Props) {
  const { snapshot } = props;
  const running = activeProfile(snapshot);
  const usable = snapshot.profiles.filter((profile) => profile.mode !== "rule-based");
  const available = kinds.filter(({ kind }) => usable.some((profile) => kindOf(profile) === kind));

  // The chosen profile follows the running one whenever that changes.
  // With nothing on, WARP is offered first: it is what reaches Discord.
  const suggested = () =>
    running?.name ??
    (snapshot.warpInstalled ? usable.find((p) => p.mode === "global" && p.route === "warp") : undefined)?.name ??
    usable.find((p) => p.mode === "global")?.name ??
    usable[0]?.name ??
    "";
  const [choice, setChoice] = useState<string>(suggested);
  const [seen, setSeen] = useState(running?.name);
  if (running?.name !== seen) {
    setSeen(running?.name);
    setChoice(suggested());
  }
  const chosen = usable.find((profile) => profile.name === choice) ?? usable[0];

  return (
    <div className="flex min-h-full flex-col gap-3 px-6 pt-4 pb-4">
      <Hero {...props} running={running} chosen={chosen} />
      <RouteSelector
        snapshot={snapshot}
        profiles={usable}
        kinds={available}
        chosen={chosen}
        running={running}
        onChoose={setChoice}
      />
      <ConnectionPath snapshot={snapshot} running={running} check={props.check} checking={props.checking} phase={props.status.phase} />
      <Checks snapshot={snapshot} check={props.check} history={props.history} checking={props.checking} />
    </div>
  );
}

function Hero({
  status,
  checking,
  pending,
  running,
  chosen,
  onCheck,
  onStart,
  onStop,
  onOpenApps,
}: Props & { running: Profile | undefined; chosen: Profile | undefined }) {
  const service = status.service;
  const color = phaseColor[status.phase];

  let control: ReactNode;
  if (pending) {
    control = (
      <Button variant="secondary" busy>
        {status.title}
      </Button>
    );
  } else if (!chosen || chosen.mode === "direct") {
    control = running ? (
      <Button variant="secondary" onClick={onStop}>
        {t("Disconnect")}
      </Button>
    ) : (
      <Tooltip text={t("Choose Proxy, WARP or Apps below")}>
        <Button variant="primary" disabled>
          {t("Connect")}
        </Button>
      </Tooltip>
    );
  } else if (running?.name === chosen.name) {
    const again = running;
    control = (
      <>
        {status.retry && (
          <Button variant="primary" onClick={() => onStart(again.name, connectLabel(again))}>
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
      <Button variant="primary" onClick={() => onStart(chosen.name, connectLabel(chosen))}>
        {running ? t("Switch to {name}", { name: chosen.name }) : t("Connect")}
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
        <dl className="flex shrink-0 items-center gap-6">
          <Metric hideNarrow term={t("Route")} value={running ? (running.route === "warp" ? "WARP" : t("Proxy")) : t("Direct")} />
          <Metric
            term="Discord"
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
    <div className={clsx("flex items-baseline gap-2", hideNarrow && "max-[920px]:hidden")}>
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
  profiles,
  kinds: shown,
  chosen,
  running,
  onChoose,
}: {
  snapshot: Snapshot;
  profiles: Profile[];
  kinds: typeof kinds;
  chosen: Profile | undefined;
  running: Profile | undefined;
  onChoose(name: string): void;
}) {
  const chosenKind = chosen ? kindOf(chosen) : "direct";
  const appProfiles = profiles.filter((profile) => kindOf(profile) === "apps");
  const hint = kinds.find((item) => item.kind === chosenKind)?.hint;

  return (
    <section aria-labelledby="route-label" className="shrink-0">
      <SectionLabel>
        <span id="route-label">{t("Route")}</span>
      </SectionLabel>
      <div role="radiogroup" aria-labelledby="route-label" className="flex gap-1 rounded-lg bg-bg-1 p-1 shadow-[inset_0_0_0_1px_var(--color-line)]">
        {shown.map(({ kind, label, icon: Icon }) => {
          const on = chosenKind === kind;
          const first = profiles.find((profile) => kindOf(profile) === kind);
          const live = running ? kindOf(running) === kind : kind === "direct";
          const needsWarp = (kind === "warp" || (kind === "apps" && first?.route === "warp")) && !snapshot.warpInstalled;
          return (
            <button
              key={kind}
              role="radio"
              aria-checked={on}
              disabled={!first || (kind === "warp" && needsWarp)}
              onClick={() => {
                if (!first || on) return;
                onChoose(kind === "apps" && running && kindOf(running) === "apps" ? running.name : first.name);
              }}
              onKeyDown={(event) => {
                const index = shown.findIndex((item) => item.kind === kind);
                const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
                if (!step) return;
                event.preventDefault();
                const next = shown[(index + step + shown.length) % shown.length];
                const profile = profiles.find((candidate) => kindOf(candidate) === next.kind);
                if (profile) onChoose(profile.name);
                const buttons = event.currentTarget.parentElement?.querySelectorAll("button");
                buttons?.[(index + step + shown.length) % shown.length]?.focus();
              }}
              tabIndex={on ? 0 : -1}
              className={clsx(
                "relative flex h-9 flex-1 items-center justify-center gap-2 rounded-md text-[13px] transition-colors duration-150",
                on ? "text-fg" : "text-fg-2 hover:text-fg",
                "disabled:opacity-40",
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
              {live && (
                <span className="relative">
                  <StatusDot color={palette.ok} size={5} />
                  <span className="sr-only">{t("(on now)")}</span>
                </span>
              )}
            </button>
          );
        })}
      </div>
      <div className="mt-1.5 flex h-6 items-center gap-2 text-[12.5px] text-fg-3">
        {chosenKind === "apps" && appProfiles.length > 1 ? (
          <select
            value={chosen?.name}
            onChange={(event) => onChoose(event.target.value)}
            aria-label={t("App profile")}
            className="h-6 rounded-md bg-bg-2 px-1.5 text-[12px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none"
          >
            {appProfiles.map((profile) => (
              <option key={profile.name} value={profile.name}>
                {profile.name}
              </option>
            ))}
          </select>
        ) : null}
        <span className="truncate">{chosen ? profileSummary(chosen, snapshot) : null}</span>
        {hint && (
          <Tooltip text={t(hint)}>
            <span tabIndex={0} className="grid size-4 place-items-center rounded-full text-fg-3 hover:text-fg-2" aria-label={t("More about this route")}>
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
}: {
  snapshot: Snapshot;
  running: Profile | undefined;
  check: ConnectionCheck | null;
  checking: boolean;
  phase: Status["phase"];
}) {
  const discord = check?.targets.find((target) => target.name === "Discord");
  const middle: { label: string; icon: LucideIcon; sub?: string } | null = !running
    ? null
    : running.route === "warp"
      ? { label: "WARP", icon: Cloud, sub: running.mode === "application" ? t("local proxy") : t("whole Mac") }
      : { label: t("Proxy"), icon: Shuffle, sub: snapshot.engine.state === "running" ? snapshot.engine.proxy : undefined };
  const source =
    running?.mode === "application"
      ? { label: nameList(enabledApps(running)), icon: AppWindow }
      : { label: t("This Mac"), icon: Laptop };

  const reach = discord ? (discord.ok ? "ok" : "bad") : "unknown";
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
        <PathNode icon={MessagesSquare} label="Discord" sub={discord?.host} state={reach} />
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
 * A stretch of the path, drawn as a fibre: a fine core with a soft glow.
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
}: {
  snapshot: Snapshot;
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
}) {
  const { engine } = snapshot;
  const running = activeProfile(snapshot);
  const rows: Row[] = [];

  if (check) {
    for (const target of check.targets) {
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
    rows.push(
      { icon: MessagesSquare, name: "Discord", host: "discord.com", state: "wait", value: t("Checking") },
      { icon: Globe, name: "Internet", host: "www.cloudflare.com", state: "wait", value: t("Checking") },
    );
  }
  if (check?.warp) {
    rows.push({
      icon: Cloud,
      name: "WARP",
      host: check.warp.mode ?? "",
      state: check.warp.connected ? "ok" : "off",
      value: t(check.warp.status),
    });
  } else if (!snapshot.warpInstalled) {
    rows.push({ icon: Cloud, name: "WARP", host: "", state: "off", value: t("Not installed") });
  }
  if (engine.state === "running" && engine.proxy) {
    const warp = running?.route === "warp";
    rows.push({
      icon: Shuffle,
      name: warp ? "WARP proxy" : "Proxy",
      host: `${warp ? "socks5" : "http"}://${engine.proxy}`,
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
