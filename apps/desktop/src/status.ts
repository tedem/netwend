import { enabledApps, nameList, runningProfile } from "./describe";
import { t } from "./i18n";
import type { ConnectionCheck, Profile, Snapshot, TargetCheck } from "./types";
import { palette } from "./palette";

/**
 * What the window shows at a glance. The route (what Netwend is doing) and
 * the service (whether Discord answers) are kept apart on purpose.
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
  /** Discord's latest answer, when there is one. */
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

export function routeName(profile: Profile | undefined): string {
  if (!profile) return t("Direct");
  const via = profile.route === "warp" ? "Cloudflare WARP" : t("Netwend proxy");
  return profile.mode === "application" ? `${via}, ${nameList(enabledApps(profile))}` : via;
}

function onTitle(profile: Profile | undefined): string {
  if (!profile) return t("Netwend is off");
  const apps = nameList(enabledApps(profile));
  if (profile.route === "warp") return profile.mode === "application" ? t("WARP is active for {apps}", { apps }) : t("WARP is active");
  return profile.mode === "application" ? t("Proxy is active for {apps}", { apps }) : t("Proxy is active");
}

/** Reads the latest check against what runs. `pending` is set while a start or stop runs. */
export function status(snapshot: Snapshot, check: ConnectionCheck | null, pending: string | null): Status {
  const profile = activeProfile(snapshot);
  const route = routeName(profile);
  const service = check?.targets.find((target) => target.name === "Discord") ?? null;
  const internet = check?.targets.find((target) => target.name === "Internet");
  const base = { route, service, title: onTitle(profile) };

  if (pending) {
    return { ...base, phase: "connecting", label: t("Connecting"), title: pending, detail: t("This takes a few seconds.") };
  }
  if (!check) {
    return { ...base, phase: "checking", label: t("Checking"), detail: t("Asking Discord and the wider internet.") };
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
      detail: t("Neither Discord nor the wider internet answered. Check your network."),
    };
  }
  if (!profile) {
    return {
      ...base,
      phase: "idle",
      label: t("Direct"),
      detail: service?.ok
        ? t("Every app connects directly.")
        : t("Every app connects directly, and Discord doesn't answer that way. Connect through WARP."),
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
            ? t("All of this Mac's traffic goes through WARP.")
            : t("Apps set to Netwend's proxy go through it."),
    };
  }
  return {
    ...base,
    phase: "error",
    label: t("Blocked"),
    detail:
      profile.route === "warp"
        ? t("The internet works, but Discord doesn't answer through WARP.")
        : t("The internet works, but Discord doesn't answer through the proxy. Try WARP."),
  };
}
