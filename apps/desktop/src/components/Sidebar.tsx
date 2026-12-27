import clsx from "clsx";
import { AudioWaveform, Download, FlaskConical, Globe, Power, Settings2, type LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import { t } from "../i18n";
import { useMonitorRunning } from "../monitor";
import { palette } from "../palette";
import { useRuns } from "../runs";
import { ariaShortcut, platform, shortcut } from "../platform";
import { phaseColor, type Status } from "../status";
import type { ReleaseInfo } from "../types";
import { Logomark, StatusDot } from "./ui";

export type Screen = "Connection" | "Monitor" | "Tests" | "DNS" | "Settings";

interface Item {
  name: Screen;
  icon: LucideIcon;
  /** With Command on macOS and Control elsewhere, it opens the screen. */
  key: string;
}

export const screens: Item[] = [
  { name: "Connection", icon: Power, key: "1" },
  { name: "Monitor", icon: AudioWaveform, key: "2" },
  { name: "Tests", icon: FlaskConical, key: "3" },
  { name: "DNS", icon: Globe, key: "4" },
];
export const settingsItem: Item = { name: "Settings", icon: Settings2, key: "," };

/** The screen's name in the app's language. */
function screenName(name: Screen): string {
  switch (name) {
    case "Connection":
      return t("Connection");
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

function NavItem({ item, here, onGo }: { item: Item; here: boolean; onGo(screen: Screen): void }) {
  const Icon = item.icon;
  const watching = useMonitorRunning();
  const testing = useRuns().active !== null;
  const measuring = item.name === "Monitor" ? watching : item.name === "Tests" && testing;
  return (
    <li className="relative">
      {here && (
        <motion.span
          layoutId="nav-here"
          className="absolute inset-0 rounded-md bg-bg-3 shadow-[inset_0_0_0_1px_var(--color-line)]"
          transition={{ type: "spring", stiffness: 520, damping: 42 }}
        >
          {/* A lit fiber end marks where you are. */}
          <span className="absolute top-1/2 -left-2 h-4 w-[2px] -translate-y-1/2 rounded-full bg-accent shadow-[0_0_8px_var(--color-accent)]" />
        </motion.span>
      )}
      <button
        type="button"
        aria-current={here ? "page" : undefined}
        aria-keyshortcuts={ariaShortcut(item.key)}
        onClick={() => onGo(item.name)}
        className={clsx(
          "group relative flex h-8 w-full items-center gap-2.5 rounded-md px-2.5 text-[0.8125rem] transition-colors duration-150",
          here ? "text-fg" : "text-fg-2 hover:text-fg",
        )}
      >
        <Icon className={clsx("size-4 transition-colors", here ? "text-accent" : "text-fg-3 group-hover:text-fg-2")} strokeWidth={1.75} aria-hidden />
        {screenName(item.name)}
        {measuring && (
          <span className="relative">
            <StatusDot color={palette.accent} size={5} pulse />
            <span className="sr-only">{t("(measuring)")}</span>
          </span>
        )}
        <kbd
          aria-hidden
          className="ml-auto font-mono text-[0.65625rem] text-fg-3 opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
        >
          {shortcut(item.key)}
        </kbd>
      </button>
    </li>
  );
}

/** The window's left side: the screens, the connection in a line, and the version. */
export function Sidebar({
  screen,
  onGo,
  status,
  release,
  version,
  onUpdate,
}: {
  screen: Screen;
  onGo(screen: Screen): void;
  status: Status | null;
  release: ReleaseInfo | null;
  version: string | null;
  onUpdate(): void;
}) {
  return (
    <nav aria-label={t("Sections")} className="grain-host relative flex w-[196px] shrink-0 flex-col bg-bg-1 shadow-[inset_-1px_0_0_var(--color-line)]">
      {/* On macOS the window's buttons are drawn over the page, so the top is kept clear for them; elsewhere the system draws its own title bar. Either way this strip moves the window. */}
      <div data-tauri-drag-region className={clsx("shrink-0", platform() === "macos" ? "h-[52px]" : "h-4")} />
      <div data-tauri-drag-region className="flex items-center gap-2.5 px-4 pb-5">
        <Logomark className="pointer-events-none size-6" live />
        <span className="pointer-events-none text-[0.9375rem] font-semibold tracking-[-0.025em]">Netwend</span>
      </div>

      <ul className="flex flex-col gap-0.5 px-2">
        {screens.map((item) => (
          <NavItem key={item.name} item={item} here={screen === item.name} onGo={onGo} />
        ))}
      </ul>

      <ul className="mt-auto px-2 pt-3">
        <NavItem item={settingsItem} here={screen === settingsItem.name} onGo={onGo} />
      </ul>

      <div className="px-4 pt-3 pb-4">
        {status && (
          <div className="mb-3 grid grid-cols-[6px_1fr] items-center gap-x-2" role="status">
            <StatusDot color={phaseColor[status.phase]} pulse={status.phase === "connected"} size={6} />
            <span className="truncate text-[0.75rem] text-fg-2">{status.title}</span>
            {status.route && <span className="col-start-2 line-clamp-2 text-[0.71875rem] break-words text-fg-3">{status.route}</span>}
          </div>
        )}
        {release?.newer && (
          <button
            type="button"
            onClick={onUpdate}
            className="mb-3 flex h-8 w-full items-center gap-2 rounded-md bg-accent/12 px-2.5 text-[0.78125rem] text-fg transition-colors hover:bg-accent/20"
          >
            <Download className="size-3.5 text-accent" aria-hidden />
            {t("Update to v{version}", { version: release.latest ?? "" })}
          </button>
        )}
        {version && <p className="selectable font-mono text-[0.6875rem] text-fg-3">v{version}</p>}
      </div>
    </nav>
  );
}
