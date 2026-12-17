import clsx from "clsx";
import { Check, Search, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { errorMessage } from "../api";
import { t } from "../i18n";
import type { Backend, InstalledApp } from "../types";

/** A centred dialog over a dimmed window. Escape and the backdrop close it. */
export function Dialog({
  open,
  title,
  onClose,
  children,
}: {
  open: boolean;
  title: string;
  onClose(): void;
  children: ReactNode;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-50 grid place-items-center bg-black/55 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onMouseDown={(event) => event.target === event.currentTarget && onClose()}
        >
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-label={title}
            className="flex max-h-[86vh] w-full max-w-[460px] flex-col overflow-hidden rounded-xl bg-bg-2 shadow-[0_0_0_1px_var(--color-line-2),0_24px_64px_-16px_rgb(0_0_0/0.7)]"
            initial={{ opacity: 0, scale: 0.97, y: 6 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.97 }}
            transition={{ type: "spring", stiffness: 520, damping: 38 }}
          >
            <div className="flex items-center justify-between px-5 pt-4">
              <h2 className="text-[15px] font-medium tracking-[-0.01em]">{title}</h2>
              <button
                onClick={onClose}
                aria-label={t("Close")}
                className="grid size-7 place-items-center rounded-md text-fg-3 transition-colors hover:bg-bg-3 hover:text-fg"
              >
                <X className="size-4" aria-hidden />
              </button>
            </div>
            {children}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

/** First letter on a colour picked from the name, standing in for the app's icon. */
function Monogram({ name }: { name: string }) {
  const hue = [...name].reduce((sum, char) => sum + char.charCodeAt(0), 0) % 360;
  return (
    <span
      className="grid size-7 shrink-0 place-items-center rounded-md text-[12px] font-semibold"
      style={{ background: `oklch(0.32 0.04 ${hue})`, color: `oklch(0.86 0.08 ${hue})` }}
      aria-hidden
    >
      {name.charAt(0).toUpperCase()}
    </span>
  );
}

/** A searchable list of this computer's apps with a check box each. */
export function AppList({
  backend,
  chosen,
  onChange,
  focusSearch = false,
}: {
  backend: Backend;
  chosen: string[];
  onChange(paths: string[]): void;
  focusSearch?: boolean;
}) {
  const [apps, setApps] = useState<InstalledApp[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");

  useEffect(() => {
    backend.installedApps().then(setApps, (caught) => setError(errorMessage(caught)));
  }, [backend]);

  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const list = apps ?? [];
    // Apps already in the profile stay listed even if they moved.
    const missing = chosen
      .filter((path) => !list.some((app) => app.path === path))
      .map((path) => ({ name: path.split(/[\\/]/).pop()!.replace(/\.(app|exe)$/i, ""), path, proxyAware: true }));
    return [...missing, ...list].filter((app) => app.name.toLowerCase().includes(needle));
  }, [apps, chosen, query]);

  const toggle = (path: string) =>
    onChange(chosen.includes(path) ? chosen.filter((item) => item !== path) : [...chosen, path]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <label className="relative mx-5 mt-3 block">
        <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-fg-3" aria-hidden />
        <input
          autoFocus={focusSearch}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("Search apps")}
          aria-label={t("Search apps")}
          spellCheck={false}
          className="h-8 w-full rounded-md bg-bg-0 pr-3 pl-8 text-[13px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
        />
      </label>
      <ul className="thin-scroll mt-2 min-h-40 flex-1 px-3 pb-2">
        {error && <li className="px-2 py-2 text-[13px] text-bad">{error}</li>}
        {!apps && !error && <li className="px-2 py-2 text-[13px] text-fg-3">{t("Looking for apps")}</li>}
        {apps && shown.length === 0 && <li className="px-2 py-2 text-[13px] text-fg-3">{t("No app matches.")}</li>}
        {shown.map((app) => {
          const on = chosen.includes(app.path);
          return (
            <li key={app.path}>
              <button
                type="button"
                onClick={() => toggle(app.path)}
                aria-pressed={on}
                className={clsx(
                  "flex w-full items-center gap-3 rounded-md px-2 py-1.5 text-left transition-colors duration-150",
                  on ? "bg-accent/8" : "hover:bg-bg-3",
                )}
              >
                <Monogram name={app.name} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px]">{app.name}</span>
                  <span className={clsx("block text-[11.5px]", app.proxyAware ? "text-fg-3" : "text-warn")}>
                    {app.proxyAware ? t("Works with Netwend") : t("May ignore the route")}
                  </span>
                </span>
                <span
                  className={clsx(
                    "grid size-4 place-items-center rounded-[4px] transition-colors",
                    on ? "bg-accent text-bg-0" : "shadow-[inset_0_0_0_1px_var(--color-line-2)]",
                  )}
                >
                  {on && <Check className="size-3" strokeWidth={3} aria-hidden />}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Footer row with the dialog's actions. */
export function DialogActions({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <div className="flex items-center gap-2 border-t border-line px-5 py-3">
      <span className="min-w-0 flex-1 text-[12px] text-fg-3">{note}</span>
      {children}
    </div>
  );
}

