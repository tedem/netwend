import { warpAvailable } from "./components/WarpTermsDialog";
import type { Profile, Route, Snapshot } from "./types";

/** Whether `profile` opens Discord itself, with its own route. */
function carriesDiscord(profile: Profile): boolean {
  return (
    profile.mode === "application" &&
    profile.apps.some((app) => app.enabled && /discord/i.test(`${app.name} ${app.executable}`))
  );
}

/** The name of the profile behind Overview's Apps route. */
export const APPS_PROFILE = "apps";

/** The route a profile Netwend makes for apps takes: WARP (the app's or Netwend Tunnel) when there is one. */
export function appRoute(snapshot: Snapshot): Route {
  return warpAvailable(snapshot, "application") ? "warp" : "direct";
}

/** The profile Overview's Discord route starts, preferring one on the route Discord needs. */
export function discordProfile(snapshot: Snapshot): Profile | undefined {
  const candidates = snapshot.profiles.filter((profile) => profile.name !== APPS_PROFILE && carriesDiscord(profile));
  const route = appRoute(snapshot);
  return candidates.find((profile) => profile.route === route) ?? candidates[0];
}

/** A name for a new Discord profile that no profile has yet. */
export function freeDiscordName(snapshot: Snapshot): string {
  const taken = new Set(snapshot.profiles.map((profile) => profile.name));
  for (const name of ["discord", "netwend-discord"]) if (!taken.has(name)) return name;
  let index = 2;
  while (taken.has(`discord-${index}`)) index += 1;
  return `discord-${index}`;
}

/** The profile behind Overview's Apps route, once the user has chosen its apps. */
export function appsProfile(snapshot: Snapshot): Profile | undefined {
  return snapshot.profiles.find((profile) => profile.name === APPS_PROFILE && profile.mode === "application");
}
