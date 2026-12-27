import { msg, t } from "./i18n";
import type { Mode, Profile, Snapshot } from "./types";

/** English mode names; pass one through `t()` where it is shown. */
export const modeNames: Record<Mode, string> = {
  direct: msg("Direct"),
  global: msg("Whole computer"),
  application: msg("Chosen apps"),
  "rule-based": msg("Rules"),
};

/** Where Netwend Tunnel goes out, in a word or two. */
export function tunnelExit(snapshot: Snapshot): string {
  switch (snapshot.tunnelProvider) {
    case "proxy":
      return t("your own proxy");
    case "wireguard":
      return t("your WireGuard server");
    default:
      return t("Cloudflare's network");
  }
}

/** Whether Netwend Tunnel can start here: on WARP's network it needs the built-in client. */
export function tunnelAvailable(snapshot: Snapshot): boolean {
  return snapshot.tunnelProvider !== "warp" || snapshot.warpBuiltin;
}

/** "Discord", "Discord and Slack", "Discord, Slack, and 2 more". */
export function nameList(names: string[]): string {
  if (names.length <= 1) return names.join("");
  if (names.length === 2) return t("{first} and {second}", { first: names[0], second: names[1] });
  return t("{first}, {second}, and {count} more", { first: names[0], second: names[1], count: names.length - 2 });
}

export function enabledApps(profile: Profile | undefined): string[] {
  return (profile?.apps ?? []).filter((app) => app.enabled).map((app) => app.name);
}

/** The running profile, unless it is the direct one, which changes nothing. */
export function activeProfile(snapshot: Snapshot): Profile | undefined {
  const { engine } = snapshot;
  if (engine.state !== "running") return undefined;
  return snapshot.profiles.find((profile) => profile.name === engine.profile && profile.mode !== "direct");
}
