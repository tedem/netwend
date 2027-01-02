import { usesTunnel } from "./connection";
import { activeProfile, enabledApps, nameList } from "./describe";
import { fromBackend, t } from "./i18n";
import { palette } from "./palette";
import type { ConnectionCheck, Profile, Snapshot } from "./types";

/** What the window shows at a glance: whether Netwend connects anything, and whether the wider internet answers. */
export type Phase = "connected" | "connecting" | "idle" | "error" | "checking";

export interface Status {
  phase: Phase;
  /** One or two words: "Connected", "Not connected". */
  title: string;
  /** What connects and how, such as "No tunnel, whole computer"; null while nothing does. */
  route: string | null;
  /** One sentence on what to know or do next. */
  detail: string;
  /** The running profile dropped and can be started again as it is. */
  retry?: boolean;
}

/** A start or a stop that is running. */
export interface Pending {
  /** It is a stop; otherwise a start. */
  stopping: boolean;
}

export const phaseColor: Record<Phase, string> = {
  connected: palette.ok,
  connecting: palette.warn,
  idle: palette.fg3,
  error: palette.bad,
  checking: palette.accent,
};

/** What carries `profile`'s traffic, in plain words. */
function viaName(snapshot: Snapshot, profile: Profile): string {
  if (usesTunnel(snapshot, profile)) return t("Netwend Tunnel");
  if (profile.route === "tor") return "Tor";
  if (profile.route === "warp") return "Cloudflare WARP";
  return profile.mode === "global" && profile.route === "direct" ? t("Netwend proxy") : t("No tunnel");
}

function routeName(snapshot: Snapshot, profile: Profile): string {
  const via = viaName(snapshot, profile);
  if (profile.mode === "application") return `${via}, ${nameList(enabledApps(profile))}`;
  return profile.route === "direct" ? via : `${via}, ${t("whole computer")}`;
}

/** What it means that `profile` is on. */
function meaning(profile: Profile): string {
  if (profile.mode === "application") return t("Only these apps take the route. Everything else connects directly.");
  switch (profile.route) {
    case "no-tunnel":
      return t("Browsers and apps connect straight to each site, past blocks that read its name. Your IP address doesn't change.");
    case "tunnel":
      return t("Browsers and apps go through Netwend Tunnel. Voice connects directly.");
    case "tor":
      return t("Sites see the address of a Tor server instead of yours. Voice, and apps that ignore the system's proxy, still connect directly.");
    case "warp":
      return t("All of this computer's traffic goes through WARP, voice included.");
    case "direct":
      return t("Apps set to Netwend's proxy go through it.");
  }
}

/**
 * Reads the latest check against what runs. `pending` is set while a start or
 * a stop runs. Only the wider internet counts here: What a site of the
 * user's does is said beside it.
 */
export function status(snapshot: Snapshot, check: ConnectionCheck | null, pending: Pending | null): Status {
  const profile = activeProfile(snapshot);
  const route = profile ? routeName(snapshot, profile) : null;
  if (pending) {
    return { route: null, phase: "connecting", title: pending.stopping ? t("Disconnecting") : t("Connecting"), detail: t("This takes a few seconds.") };
  }
  if (!check) return { route, phase: "checking", title: t("Checking"), detail: t("Asking the wider internet.") };
  if (profile?.route === "warp" && check.warp && !check.warp.connected) {
    return {
      route,
      phase: "error",
      title: t("WARP isn't connected"),
      retry: true,
      detail: t('WARP reports "{status}". Open the WARP app, or connect again.', { status: fromBackend(check.warp.status) }),
    };
  }
  if (!check.targets.find((target) => target.name === "Internet")?.ok) {
    // With a route on, the silence may be its own: Netwend can't tell.
    return profile
      ? {
          route,
          phase: "error",
          title: t("No connection"),
          retry: true,
          detail: t("No answer came through Netwend. Connect again, or disconnect to see whether your own network works."),
        }
      : { route, phase: "error", title: t("No connection"), detail: t("The wider internet didn't answer. Check your network.") };
  }
  if (profile) return { route, phase: "connected", title: t("Connected"), detail: meaning(profile) };
  // The settings of a route that is gone: What follows them can't connect.
  if (snapshot.leftOver) return { route, phase: "error", title: t("Netwend is off"), detail: t("Some of its settings are still in place, so browsers and apps may not connect.") };
  return { route, phase: "idle", title: t("Not connected"), detail: t("Every app connects directly.") };
}

/** The status as the menu bar icon says it, after "Netwend: ". */
export function trayText({ phase, title, route }: Status): string {
  if (phase === "idle") return t("Netwend is off");
  return phase === "connected" && route ? `${title}: ${route}` : title;
}
