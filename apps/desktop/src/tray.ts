// What Netwend's menus offer: the one of its icon in the menu bar or
// notification area, and on macOS "Connection" at the menu bar's left. What
// they can do without the window, such as opening it, is in the backend.

import { choiceOf, methodsOf, obstacle, type Choice, type Method, type Scope } from "./connection";
import { activeProfile } from "./describe";
import { t } from "./i18n";
import type { Screen } from "./components/TopBar";
import type { ReleaseInfo, Snapshot } from "./types";

/** One line of the menu. */
export type TrayItem =
  | { kind: "action"; id: string; label: string; enabled: boolean; /** The path of the app whose icon stands before it. */ app?: string }
  | { kind: "choice"; id: string; label: string; enabled: boolean; checked: boolean }
  | { kind: "menu"; label: string; enabled: boolean; items: TrayItem[] }
  | { kind: "line" };

/** What was chosen in the menu. */
export type TrayAction =
  | { do: "connect" | "disconnect" | "update" | "commands" | "theme" | "router" }
  | { do: "go"; screen: Screen }
  | { do: "method"; method: Method }
  | { do: "scope"; scope: Scope }
  | { do: "app"; executable: string };

const id = (action: TrayAction) => JSON.stringify(action);

/** The action behind an item's `id`; null for one this window didn't write. */
export function trayAction(id: string): TrayAction | null {
  try {
    const action = JSON.parse(id) as TrayAction;
    return typeof action?.do === "string" ? action : null;
  } catch {
    return null;
  }
}

export function methodName(method: Method): string {
  switch (method) {
    case "no-tunnel":
      return t("No tunnel");
    case "tunnel":
      return t("Netwend Tunnel");
    case "tor":
      return "Tor";
    case "warp":
      return t("WARP app");
  }
}

/** The connection, as both menus have it. */
export function connectionItems({ snapshot, choice, pending }: { snapshot: Snapshot; choice: Choice; pending: boolean }): TrayItem[] {
  const running = activeProfile(snapshot);
  // While connected, the marks stand at what is on, not at what may come next.
  const marked = choiceOf(snapshot, running) ?? choice;
  const apps = running?.mode === "application" ? running.apps.filter((app) => app.enabled) : [];
  const scopes: [Scope, string][] = [
    ["all", t("Whole computer")],
    ["apps", t("Chosen apps")],
  ];
  return [
    running
      ? { kind: "action", id: id({ do: "disconnect" }), label: t("Disconnect"), enabled: !pending }
      : { kind: "action", id: id({ do: "connect" }), label: t("Connect"), enabled: !pending && !obstacle(snapshot, choice) },
    { kind: "line" },
    {
      kind: "menu",
      label: t("How to connect"),
      enabled: !pending,
      items: methodsOf(snapshot).map((method) => ({
        kind: "choice",
        id: id({ do: "method", method }),
        label: methodName(method),
        enabled: !obstacle(snapshot, { ...marked, method }),
        checked: marked.method === method,
      })),
    },
    {
      kind: "menu",
      label: t("What to connect"),
      enabled: !pending,
      items: scopes.map(([scope, label]) => ({ kind: "choice", id: id({ do: "scope", scope }), label, enabled: true, checked: marked.scope === scope })),
    },
    ...(apps.length > 0
      ? [
          {
            kind: "menu" as const,
            label: t("Open an app"),
            enabled: !pending,
            items: apps.map((app) => ({ kind: "action" as const, id: id({ do: "app", executable: app.executable }), label: app.name, enabled: true, app: app.executable })),
          },
        ]
      : []),
  ];
}

/** What only the icon's menu has after it: The menu bar and the window have these elsewhere. */
export function moreItems(release: ReleaseInfo | null): TrayItem[] {
  return [
    { kind: "line" },
    ...(release?.newer ? [{ kind: "action" as const, id: id({ do: "update" }), label: t("Update to v{version}", { version: release.latest ?? "" }), enabled: true }] : []),
    { kind: "action", id: id({ do: "router" }), label: t("Router page"), enabled: true },
    { kind: "action", id: id({ do: "go", screen: "Settings" }), label: t("Settings"), enabled: true },
  ];
}
