import { enabledApps, nameList, runningProfile } from "./describe";
import { t } from "./i18n";
import type { ConnectionCheck, Profile, Snapshot, TargetCheck } from "./types";
import { palette } from "./palette";

/**
 * What the window shows at a glance. The route (what Netwend is doing) and
 * the service (whether Discord answers, or the wider internet where Discord
 * is not used) are kept apart on purpose.
 */
export type Phase = "connected" | "connecting" | "idle" | "error" | "checking";

export interface Status {
  phase: Phase;
  /** One or two words beside the status dot. */
  label: string;
  /** The headline: what is on. */
  title: string;
  /** The route in plain words, such as "Cloudflare WARP". */
  route: string;
  /** Discord's latest answer, or the wider internet's without Discord, when there is one. */
  service: TargetCheck | null;
  /** One sentence on what to know or do next. */
  detail: string;
  /** The running profile dropped and can be started again as it is. */
  retry?: boolean;
}

export const phaseColor: Record<Phase, string> = {
  connected: palette.ok,
  connecting: palette.warn,
  idle: palette.fg3,
  error: palette.bad,
  checking: palette.accent,
};

/** The running profile, unless it is the direct one, which changes nothing. */
export function activeProfile(snapshot: Snapshot): Profile | undefined {
  const profile = runningProfile(snapshot);
  return profile && profile.mode !== "direct" ? profile : undefined;
}

/** Whether `profile` runs through Netwend Tunnel: WARP's network without the WARP app. */
export function usesTunnel(snapshot: Snapshot, profile: Profile): boolean {
  return profile.route === "tunnel" || (profile.route === "warp" && profile.mode === "application" && !snapshot.warpInstalled);
}

/** What carries `profile`'s traffic, in plain words. */
export function viaName(snapshot: Snapshot, profile: Profile): string {
  if (profile.route === "direct") return t("Netwend proxy");
  return usesTunnel(snapshot, profile) ? t("Netwend Tunnel (WARP)") : "Cloudflare WARP";
}

export function routeName(snapshot: Snapshot, profile: Profile | undefined): string {
  if (!profile) return t("Direct");
  const via = viaName(snapshot, profile);
  return profile.mode === "application" ? `${via}, ${nameList(enabledApps(profile))}` : via;
}

function onTitle(snapshot: Snapshot, profile: Profile | undefined): string {
  if (!profile) return t("Netwend is off");
  const apps = nameList(enabledApps(profile));
  if (profile.route === "tunnel") return t("Netwend Tunnel is active");
  if (usesTunnel(snapshot, profile)) return t("Netwend Tunnel is active for {apps}", { apps });
  if (profile.route === "warp") return profile.mode === "application" ? t("WARP is active for {apps}", { apps }) : t("WARP is active");
  return profile.mode === "application" ? t("Proxy is active for {apps}", { apps }) : t("Proxy is active");
}

/**
 * Reads the latest check against what runs. `pending` is set while a start or
 * stop runs. Without Discord (`withDiscord` false), only the wider internet
 * counts: Discord not answering is nobody's concern then.
 */
export function status(snapshot: Snapshot, check: ConnectionCheck | null, pending: string | null, withDiscord = true): Status {
  const profile = activeProfile(snapshot);
  const route = routeName(snapshot, profile);
  const internet = check?.targets.find((target) => target.name === "Internet");
  const service = (withDiscord ? check?.targets.find((target) => target.name === "Discord") : internet) ?? null;
  const base = { route, service, title: onTitle(snapshot, profile) };

  if (pending) {
    return { ...base, phase: "connecting", label: t("Connecting"), title: pending, detail: t("This takes a few seconds.") };
  }
  if (!check) {
    return {
      ...base,
      phase: "checking",
      label: t("Checking"),
      detail: withDiscord ? t("Asking Discord and the wider internet.") : t("Asking the wider internet."),
    };
  }
  if (profile?.route === "warp" && check.warp && !check.warp.connected) {
    return {
      ...base,
      phase: "error",
      label: t("Interrupted"),
      title: t("WARP isn't connected"),
      retry: true,
      detail: t('WARP reports "{status}". Open the WARP app, or connect again.', { status: t(check.warp.status) }),
    };
  }
  if (!service?.ok && !internet?.ok) {
    return {
      ...base,
      phase: "error",
      label: t("Offline"),
      title: t("No connection"),
      detail: withDiscord
        ? t("Neither Discord nor the wider internet answered. Check your network.")
        : t("The wider internet didn't answer. Check your network."),
    };
  }
  if (!profile) {
    return {
      ...base,
      phase: "idle",
      label: t("Direct"),
      detail: service?.ok
        ? t("Every app connects directly.")
        : t("Every app connects directly, and Discord doesn't answer that way. Choose Discord below and connect."),
    };
  }
  if (service?.ok) {
    return {
      ...base,
      phase: "connected",
      label: t("Connected"),
      detail:
        profile.mode === "application"
          ? t("Only these apps take the route. Everything else connects directly.")
          : profile.route === "warp"
            ? t("All of this computer's traffic goes through WARP.")
            : profile.route === "tunnel"
              ? t("Browsers and apps that follow the system proxy go through Netwend Tunnel.")
              : t("Apps set to Netwend's proxy go through it."),
    };
  }
  return {
    ...base,
    phase: "error",
    label: t("Blocked"),
    detail:
      profile.route === "tunnel"
        ? t("The internet works, but Discord doesn't answer through Netwend Tunnel.")
        : profile.route === "warp"
        ? t("The internet works, but Discord doesn't answer through WARP.")
        : t("The internet works, but Discord doesn't answer through the proxy. Try WARP."),
  };
}
