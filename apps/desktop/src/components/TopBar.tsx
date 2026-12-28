import clsx from "clsx";
import { Activity, ArrowDownToLine, FlaskConical, Globe, LoaderCircle, Moon, Network, Power, Search, Settings, Stethoscope, Sun, type LucideIcon } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { t } from "../i18n";
import { EASE } from "../motion";
import { useMonitorRunning } from "../monitor";
import { palette } from "../palette";
import { ariaShortcut, shortcut } from "../platform";
import { useRuns } from "../runs";
import { phaseColor, type Status } from "../status";
import type { ReleaseInfo } from "../types";
import { OPEN_COMMANDS } from "./Commands";
import { Button, IconButton, StatusDot, Tooltip } from "./ui";

export type Screen = "Connection" | "Checkup" | "Monitor" | "Tests" | "DNS" | "Settings";

/** A part of Tests, and the host to have there. */
export interface Place {
  tab: "connection" | "site" | "load";
  host?: string;
}

interface Item {
  name: Screen;
  icon: LucideIcon;
  /** With Command on macOS and Control elsewhere, it opens the screen. */
  key: string;
}

export const screens: Item[] = [
  { name: "Connection", icon: Network, key: "1" },
  { name: "Checkup", icon: Stethoscope, key: "2" },
  { name: "Monitor", icon: Activity, key: "3" },
  { name: "Tests", icon: FlaskConical, key: "4" },
  { name: "DNS", icon: Globe, key: "5" },
];
export const settingsItem: Item = { name: "Settings", icon: Settings, key: "," };

/** The screen's name in the app's language. */
export function screenName(name: Screen): string {
  switch (name) {
    case "Connection":
      return t("Connection");
    case "Checkup":
      return t("Checkup");
    case "Monitor":
      return t("Monitor");
    case "Tests":
      return t("Tests");
    case "DNS":
      return "DNS";
    case "Settings":
      return t("Settings");
  }
}

/** The surface that holds a group of the bar's buttons. */
const group = "flex h-10 items-center gap-0.5 rounded-full bg-rest p-1 shadow-[0_0_0_1px_var(--color-line),0_1px_2px_rgb(0_0_0/0.05),0_4px_16px_rgb(0_0_0/0.05)]";

/**
 * The bar at the top: the screens as tabs in the middle, and at the right
 * an update when there is one, the list of everything Netwend can do, and
 * Settings. macOS draws the window's buttons over its left end. The rest of
 * it moves the window.
 */
export function TopBar({
  screen,
  onGo,
  status,
  release,
  theme,
  power,
  onTheme,
  onUpdate,
}: {
  screen: Screen;
  onGo(screen: Screen): void;
  status: Status | null;
  release: ReleaseInfo | null;
  theme: "light" | "dark";
  /** The connection's switch, for the screens without the large button; null until it is known. */
  power: { on: boolean; busy: boolean; press(): void } | null;
  onTheme(): void;
  onUpdate(): void;
}) {
  const watching = useMonitorRunning();
  const { active } = useRuns();
  /** What goes on in a screen that isn't in front, as a dot on its tab. */
  const mark = (name: Screen): { color: string; words: string } | null => {
    if (name === "Connection") return status && (status.phase === "connected" || status.phase === "error") ? { color: phaseColor[status.phase], words: status.title } : null;
    const measuring = name === "Monitor" ? watching : name === "Checkup" ? active === "checkup" : name === "Tests" && active !== null && active !== "checkup";
    return measuring ? { color: palette.accent, words: t("(measuring)") } : null;
  };
  return (
    <header data-tauri-drag-region className="absolute inset-x-0 top-0 z-20 grid h-14 grid-cols-[1fr_auto_1fr] items-center gap-3 px-4">
      <nav aria-label={t("Sections")} className="col-start-2">
        <ul className={group}>
          {screens.map((item) => {
            const here = item.name === screen;
            const dot = here ? null : mark(item.name);
            return (
              <li key={item.name} className="relative">
                {here && (
                  <motion.span
                    layoutId="tab-here"
                    className="absolute inset-0 rounded-full bg-accent/12"
                    transition={{ type: "spring", stiffness: 520, damping: 42 }}
                  />
                )}
                <Tooltip text={shortcut(item.key)} side="bottom">
                  <button
                    type="button"
                    aria-current={here ? "page" : undefined}
                    aria-keyshortcuts={ariaShortcut(item.key)}
                    onClick={() => onGo(item.name)}
                    className={clsx("relative flex h-8 items-center gap-2 rounded-full pr-3.5 pl-3 text-[0.8125rem] font-medium transition-colors", here ? "text-fg" : "text-fg-2 hover:bg-fill hover:text-fg")}
                  >
                    <span className="relative">
                      <item.icon className={clsx("size-4 transition-colors", here ? "text-accent" : "text-fg-3")} strokeWidth={here ? 2.1 : 1.8} aria-hidden />
                      {dot && (
                        <span className="absolute -top-[3px] -right-[3px] flex rounded-full bg-rest p-[1.5px]">
                          <StatusDot color={dot.color} size={6} />
                        </span>
                      )}
                    </span>
                    {screenName(item.name)}
                    {dot && <span className="sr-only">{dot.words}</span>}
                  </button>
                </Tooltip>
              </li>
            );
          })}
        </ul>
      </nav>
      <div className="flex items-center justify-end">
        <div className={group}>
          {release?.newer && (
            <Tooltip text={t("Update to v{version}", { version: release.latest ?? "" })} side="bottom">
              <Button size="sm" variant="primary" onClick={onUpdate} className="mr-0.5 !h-8">
                <ArrowDownToLine className="size-3.5" aria-hidden />
                <span className="sr-only min-[940px]:not-sr-only">{t("Update")}</span>
              </Button>
            </Tooltip>
          )}
          {power && screen !== "Connection" && (
            <IconButton
              side="bottom"
              label={power.on ? t("Disconnect") : t("Connect")}
              disabled={power.busy}
              onClick={power.press}
              className={clsx("!size-8 !rounded-full", power.on && !power.busy && "!bg-main !text-white hover:!bg-main-hi")}
            >
              {power.busy ? <LoaderCircle className="size-4 animate-spin" aria-hidden /> : <Power className="size-4" strokeWidth={2.1} aria-hidden />}
            </IconButton>
          )}
          <IconButton
            side="bottom"
            label={`${t("Search commands")} ${shortcut("K")}`}
            aria-haspopup="dialog"
            aria-keyshortcuts={ariaShortcut("K")}
            onClick={() => window.dispatchEvent(new Event(OPEN_COMMANDS))}
            className="!size-8 !rounded-full"
          >
            <Search className="size-4" strokeWidth={1.9} aria-hidden />
          </IconButton>
          <IconButton side="bottom" label={theme === "dark" ? t("Use the light theme") : t("Use the dark theme")} onClick={onTheme} className="!size-8 !rounded-full">
            {/* One goes down as the other comes up. */}
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.span
                key={theme}
                initial={{ y: 12, rotate: -50, opacity: 0 }}
                animate={{ y: 0, rotate: 0, opacity: 1 }}
                exit={{ y: -12, rotate: 50, opacity: 0 }}
                transition={{ duration: 0.22, ease: EASE }}
              >
                {theme === "dark" ? <Sun className="size-4" strokeWidth={1.9} aria-hidden /> : <Moon className="size-4" strokeWidth={1.9} aria-hidden />}
              </motion.span>
            </AnimatePresence>
          </IconButton>
          <IconButton
            side="bottom"
            label={`${t("Settings")} ${shortcut(settingsItem.key)}`}
            aria-current={screen === "Settings" ? "page" : undefined}
            aria-keyshortcuts={ariaShortcut(settingsItem.key)}
            onClick={() => onGo("Settings")}
            className={clsx("!size-8 !rounded-full", screen === "Settings" && "bg-accent/12 !text-accent")}
          >
            <Settings className="size-4" strokeWidth={1.9} aria-hidden />
          </IconButton>
        </div>
      </div>
    </header>
  );
}
