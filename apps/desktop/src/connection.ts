// What Connection asks: what to connect, and how. Behind each answer is a
// profile of the config file.

import { nameList, tunnelAvailable } from "./describe";
import { t } from "./i18n";
import type { ConnectionCheck, Profile, Route, Snapshot } from "./types";

/** What connects: the whole computer, or only the chosen apps. */
export type Scope = "all" | "apps";

/** How it connects: straight to each site, through Netwend Tunnel, through the Tor network, or through the WARP app. */
export type Method = "no-tunnel" | "tunnel" | "tor" | "warp";

export interface Choice {
  scope: Scope;
  method: Method;
}

/** What the window starts with. */
const DEFAULT: Choice = { scope: "all", method: "no-tunnel" };

/** The profile behind the chosen apps. */
const APPS_PROFILE = "apps";

/** The route the chosen apps' profile takes for each method. */
export const appsRoute: Record<Method, Route> = { "no-tunnel": "direct", tunnel: "tunnel", tor: "tor", warp: "warp" };

/** The chosen apps, once there are some. */
export function appsProfile(snapshot: Snapshot): Profile | undefined {
  return snapshot.profiles.find((profile) => profile.name === APPS_PROFILE && profile.mode === "application");
}

/** The profile that connects the whole computer by `method`. */
export function wholeProfile(snapshot: Snapshot, method: Method): Profile | undefined {
  return snapshot.profiles.find((profile) => profile.mode === "global" && profile.route === method);
}

/**
 * Whether `profile` runs through Netwend Tunnel. A WARP profile with chosen
 * apps does too, where the WARP app isn't installed or the user has a way
 * out of their own.
 */
export function usesTunnel(snapshot: Snapshot, profile: Profile): boolean {
  return (
    profile.route === "tunnel" ||
    (profile.route === "warp" && profile.mode === "application" && (!snapshot.warpInstalled || snapshot.tunnelProvider !== "warp"))
  );
}

/**
 * The answers a running profile stands for. None for one that only offers
 * Netwend's proxy to apps that are set to it, which the config file can hold.
 */
export function choiceOf(snapshot: Snapshot, profile: Profile | undefined): Choice | undefined {
  if (!profile || (profile.mode === "global" && profile.route === "direct")) return undefined;
  const method =
    usesTunnel(snapshot, profile) ? "tunnel"
    : profile.route === "warp" || profile.route === "tor" ? profile.route
    : "no-tunnel";
  return { scope: profile.mode === "application" ? "apps" : "all", method };
}

export const sameChoice = (a: Choice | undefined, b: Choice) => a?.scope === b.scope && a.method === b.method;

/** The methods to offer. The WARP app's is there only with the app. */
export function methodsOf(snapshot: Snapshot): Method[] {
  return snapshot.warpInstalled ? ["no-tunnel", "tunnel", "tor", "warp"] : ["no-tunnel", "tunnel", "tor"];
}

/** Why this can't be connected here, in a sentence; null when it can. */
export function obstacle(snapshot: Snapshot, { scope, method }: Choice): string | null {
  if (method === "tunnel" && !tunnelAvailable(snapshot)) return t("This build of Netwend has no Netwend Tunnel.");
  if (method === "tor" && !snapshot.torAvailable) return t("This build of Netwend has no Tor.");
  if (method === "warp" && !snapshot.warpInstalled) return t("Cloudflare WARP isn't installed.");
  if (method === "warp" && scope === "apps" && snapshot.tunnelProvider !== "warp") {
    return t("Chosen apps take Netwend Tunnel while it goes out your own way.");
  }
  if (scope === "all" && !wholeProfile(snapshot, method)) return t("The config file has no profile for this.");
  return null;
}

/**
 * `choice`, or the nearest one that works here. Tor stays even where it
 * doesn't: Whoever chose it wants their address hidden, so nothing that
 * shows it may take its place unasked.
 */
export function settle(snapshot: Snapshot, choice: Choice): Choice {
  if (choice.method === "tor" || !obstacle(snapshot, choice)) return choice;
  const tunnel: Choice = { ...choice, method: "tunnel" };
  return choice.method === "warp" && !obstacle(snapshot, tunnel) ? tunnel : { ...choice, method: "no-tunnel" };
}

/** Where the last choice is kept, so the window opens on it. */
export const CHOICE_KEY = "netwend-connection";
/** Where earlier versions kept it, as one of six routes. */
export const OLD_CHOICE_KEY = "netwend-route";

const SCOPES: Scope[] = ["all", "apps"];
const METHODS: Method[] = ["no-tunnel", "tunnel", "tor", "warp"];

/** A choice as it was kept, or `undefined` when it isn't one. */
export function readChoice(kept: string | null): Choice | undefined {
  const [scope, method] = (kept ?? "").split(" ");
  const choice = { scope: SCOPES.find((item) => item === scope), method: METHODS.find((item) => item === method) };
  return choice.scope && choice.method ? { scope: choice.scope, method: choice.method } : undefined;
}

/** The choice that one of the earlier version's routes stands for. Apps keep the way they took, so nobody's address starts to show. */
export function fromOldRoute(snapshot: Snapshot, route: string | null): Choice | undefined {
  switch (route) {
    case "discord":
    case "apps":
      return choiceOf(snapshot, appsProfile(snapshot)) ?? { scope: "apps", method: "no-tunnel" };
    case "proxy":
      return { scope: "all", method: "tunnel" };
    case "warp":
    case "no-tunnel":
      return { scope: "all", method: route };
    default:
      return undefined;
  }
}

export function lastChoice(snapshot: Snapshot): Choice {
  try {
    return (
      readChoice(localStorage.getItem(CHOICE_KEY)) ?? fromOldRoute(snapshot, localStorage.getItem(OLD_CHOICE_KEY)) ?? DEFAULT
    );
  } catch {
    return DEFAULT;
  }
}

export function rememberChoice({ scope, method }: Choice) {
  try {
    localStorage.setItem(CHOICE_KEY, `${scope} ${method}`);
  } catch {
    // Without storage the window opens on the default next time, which is fine.
  }
}

/** What to say about sites that don't answer while the internet does. */
export interface Advice {
  text: string;
  /** Netwend Tunnel may reach them. */
  tunnel: boolean;
}

/** Netwend only suggests another method: The user's address and route change when the user says so. */
export function advise(snapshot: Snapshot, check: ConnectionCheck | null, running: Profile | undefined): Advice | null {
  const silent = (check?.targets ?? []).filter((target) => !target.ok).map((target) => target.name);
  if (silent.length === 0 || silent.includes("Internet")) return null;
  const sites = nameList(silent);
  if (!running) return { text: t("No answer from {sites}. If your network blocks it, connecting may get past that.", { sites }), tunnel: false };
  const live = choiceOf(snapshot, running);
  if (live?.method === "no-tunnel" && !obstacle(snapshot, { ...live, method: "tunnel" })) {
    return {
      text: t("No answer from {sites} without a tunnel. Netwend Tunnel may get through; sites then see its address instead of yours.", { sites }),
      tunnel: true,
    };
  }
  if (live?.method === "tor") return { text: t("No answer from {sites} through Tor. Some sites refuse connections from it.", { sites }), tunnel: false };
  return { text: t("No answer from {sites} this way either. The site itself may be down.", { sites }), tunnel: false };
}

/** What stands between websites and this computer while `profile` runs: They see its address in place of the user's. Null when they see the connection Netwend itself has. */
export function seenThrough(profile: Profile | undefined): "tor" | "tunnel" | null {
  if (profile?.mode !== "global") return null;
  return profile.route === "tor" || profile.route === "tunnel" ? profile.route : null;
}
