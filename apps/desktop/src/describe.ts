import { t } from "./i18n";
import type { Mode, Profile, Snapshot } from "./types";
import { warpAvailable } from "./components/WarpTermsDialog";

/** English mode names; pass one through `t()` where it is shown. */
export const modeNames: Record<Mode, string> = {
  direct: "Direct",
  global: "Global",
  application: "Per app",
  "rule-based": "Rules",
};

/** Where Netwend Tunnel goes out, in a word or two. */
export function tunnelExit(snapshot: Snapshot): string {
  switch (snapshot.tunnelProvider) {
    case "proxy":
      return t("your own proxy");
    case "wireguard":
      return t("your WireGuard server");
    default:
      return "Cloudflare WARP";
  }
}

/** Whether Netwend Tunnel can start here: on WARP it needs the built-in client. */
export function tunnelAvailable(snapshot: Snapshot): boolean {
  return snapshot.tunnelProvider !== "warp" || snapshot.warpBuiltin;
}

/** What kind of profile this is, in a word or two. */
export function profileKind(profile: Profile): string {
  switch (profile.mode) {
    case "direct":
      return t("Off");
    case "global":
      return profile.route === "warp" ? t("WARP, whole computer") : profile.route === "tunnel" ? t("Netwend Tunnel, whole internet") : t("Proxy");
    case "application":
      return profile.route === "warp" ? t("WARP, chosen apps") : t("Proxy, chosen apps");
    case "rule-based":
      return t("Rules");
  }
}

/** "Discord", "Discord and Slack", "Discord, Slack and 2 more". */
export function nameList(names: string[]): string {
  if (names.length <= 1) return names.join("");
  if (names.length === 2) return t("{first} and {second}", { first: names[0], second: names[1] });
  return t("{first}, {second}, and {count} more", { first: names[0], second: names[1], count: names.length - 2 });
}

export function enabledApps(profile: Profile | undefined): string[] {
  return (profile?.apps ?? []).filter((app) => app.enabled).map((app) => app.name);
}

/** One sentence on what starting this profile does. */
export function profileSummary(profile: Profile, snapshot: Snapshot): string {
  if (profile.route === "tunnel") {
    if (snapshot.tunnelProvider !== "warp") {
      return t("Netwend points this computer's proxy settings at Netwend Tunnel, which goes out through {exit}. Browsers and apps that follow them go through it; voice keeps connecting directly. Turning off puts the settings back.", { exit: tunnelExit(snapshot) });
    }
    return snapshot.warpBuiltin
      ? t("Netwend points this computer's proxy settings at Netwend Tunnel, which uses Cloudflare's WARP network. Browsers and apps that follow them go through it; voice keeps connecting directly. Turning off puts the settings back.")
      : t("This build of Netwend has no Netwend Tunnel.");
  }
  if (profile.route === "warp" && !warpAvailable(snapshot, profile.mode)) {
    return t("Needs Cloudflare WARP. Install it from 1.1.1.1, open it once, and finish its setup.");
  }
  switch (profile.mode) {
    case "direct":
      return t("Every app connects directly. Netwend changes nothing.");
    case "global":
      return profile.route === "warp"
        ? t("All of this computer's traffic goes through WARP, voice and video included. Turning off puts your WARP settings back.")
        : t("Apps you point at Netwend's proxy go through it. Everything else, voice included, connects directly.");
    case "application": {
      const apps = nameList(enabledApps(profile));
      if (profile.route === "warp" && snapshot.tunnelProvider !== "warp") {
        return t("Netwend opens {apps} through Netwend Tunnel, which goes out through {exit}. Everything else, voice included, connects directly.", { apps, exit: tunnelExit(snapshot) });
      }
      if (profile.route === "warp" && !snapshot.warpInstalled) {
        return t("Netwend opens {apps} through Netwend Tunnel, which uses Cloudflare's WARP network. Everything else, voice included, connects directly.", { apps });
      }
      return profile.route === "warp"
        ? t("Netwend opens {apps} through WARP. Everything else, voice included, connects directly.", { apps })
        : t("Netwend opens {apps} through its proxy. Everything else, voice included, connects directly.", { apps });
    }
    case "rule-based":
      return t("Not available yet.");
  }
}

export function runningProfile(snapshot: Snapshot): Profile | undefined {
  const { engine } = snapshot;
  if (engine.state !== "running") return undefined;
  return snapshot.profiles.find((profile) => profile.name === engine.profile);
}
