import { t } from "./i18n";
import type { Mode, Profile, Snapshot } from "./types";

/** English mode names; pass one through `t()` where it is shown. */
export const modeNames: Record<Mode, string> = {
  direct: "Direct",
  global: "Global",
  application: "Per app",
  "rule-based": "Rules",
};

/** What kind of profile this is, in a word or two. */
export function profileKind(profile: Profile): string {
  switch (profile.mode) {
    case "direct":
      return t("Off");
    case "global":
      return profile.route === "warp" ? t("WARP, whole computer") : t("Proxy");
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
  return t("{first}, {second} and {count} more", { first: names[0], second: names[1], count: names.length - 2 });
}

export function enabledApps(profile: Profile | undefined): string[] {
  return (profile?.apps ?? []).filter((app) => app.enabled).map((app) => app.name);
}

/** One sentence on what starting this profile does. */
export function profileSummary(profile: Profile, snapshot: Snapshot): string {
  if (profile.route === "warp" && !snapshot.warpInstalled) {
    return t("Needs Cloudflare WARP. Install it from 1.1.1.1, open it once and finish its setup.");
  }
  switch (profile.mode) {
    case "direct":
      return t("Every app connects directly. Netwend changes nothing.");
    case "global":
      return profile.route === "warp"
        ? t("All of this computer's traffic goes through WARP, voice and video included. Turning off puts your WARP settings back.")
        : t("Apps you point at Netwend's proxy go through it. Everything else connects directly. Carries no voice.");
    case "application": {
      const apps = nameList(enabledApps(profile));
      return profile.route === "warp"
        ? t("Netwend opens {apps} through WARP. Everything else connects directly. Messages work; voice usually needs the whole-computer WARP.", { apps })
        : t("Netwend opens {apps} through its proxy. Everything else connects directly. Carries no voice.", { apps });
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
