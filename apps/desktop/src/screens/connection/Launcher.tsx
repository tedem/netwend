import { LayoutGrid, SlidersHorizontal } from "lucide-react";
import { useRef, useState } from "react";
import { AppIcon } from "../../components/AppIcon";
import { Popover, PopoverHead } from "../../components/Popover";
import { Tooltip } from "../../components/ui";
import { t } from "../../i18n";
import type { AppRule, Backend } from "../../types";

/** Side by side: three, but two for four apps, so that none is left alone. */
const columns = (apps: number) => (apps === 4 ? 2 : Math.min(3, apps));

/** Opens the connected apps through the route: one button, and behind it the apps by their own icons. */
export function Launcher({ backend, apps, disabled, onOpen, onChange }: { backend: Backend; apps: AppRule[]; disabled: boolean; onOpen(executable: string): void; /** Asks which apps are the chosen ones. */ onChange(): void }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <Tooltip text={t("Open an app")}>
        <button
          ref={button}
          type="button"
          aria-label={t("Open an app")}
          aria-haspopup="dialog"
          aria-expanded={open}
          disabled={disabled}
          onClick={() => setOpen(!open)}
          className="lifted grid size-10 place-items-center rounded-full transition-[box-shadow,opacity] disabled:opacity-50"
        >
          <LayoutGrid className="size-[17px] text-accent" strokeWidth={1.75} aria-hidden />
        </button>
      </Tooltip>
      <Popover open={open} anchor={button} label={t("Open an app")} onClose={() => setOpen(false)} className="w-[340px] p-2">
        <div className="px-2.5 pt-2 pb-2">
          <PopoverHead title={t("Open an app")}>{t("An app goes through Netwend when you open it here.")}</PopoverHead>
        </div>
        <ul className="grid gap-1" style={{ gridTemplateColumns: `repeat(${columns(apps.length)}, minmax(0, 1fr))` }}>
          {apps.map((app, index) => (
            <li key={app.executable}>
              <button
                type="button"
                data-first={index === 0 || undefined}
                aria-label={t("Open {name}", { name: app.name })}
                onClick={() => {
                  // Closed first: What came of it shows in the window behind.
                  setOpen(false);
                  onOpen(app.executable);
                }}
                className="flex w-full flex-col items-center rounded-xl px-2 py-3 -outline-offset-2 transition-colors hover:bg-fill"
              >
                <AppIcon backend={backend} name={app.name} path={app.executable} className="size-13" />
                <span className="mt-1.5 line-clamp-2 w-full text-center text-[0.8125rem] leading-[1.3] text-fg-2">{app.name}</span>
              </button>
            </li>
          ))}
        </ul>
        <div className="mt-2 border-t border-line pt-2">
          <button
            type="button"
            onClick={() => {
              setOpen(false);
              onChange();
            }}
            className="flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-left text-[0.8125rem] font-medium -outline-offset-2 transition-colors hover:bg-fill"
          >
            <SlidersHorizontal className="ml-1 size-4 text-fg-2" strokeWidth={1.75} aria-hidden />
            {t("Change apps")}
          </button>
        </div>
      </Popover>
    </>
  );
}
