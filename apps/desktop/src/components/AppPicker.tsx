import clsx from "clsx";
import { Check, Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { errorMessage } from "../api";
import { fromBackend, t } from "../i18n";
import type { Backend, InstalledApp } from "../types";
import { inputClass } from "./ui";

/** First letter on a color picked from the name, standing in for the app's icon. */
function Monogram({ name }: { name: string }) {
  const hue = [...name].reduce((sum, char) => sum + char.charCodeAt(0), 0) % 360;
  return (
    <span
      className="grid size-7 shrink-0 place-items-center rounded-md text-[0.75rem] font-semibold"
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
    // Apps chosen before stay listed even if they moved.
    const missing = chosen
      .filter((path) => !list.some((app) => app.path === path))
      .map((path) => ({ name: path.split(/[\\/]/).pop()!.replace(/\.(app|exe)$/i, ""), path, proxyAware: true }));
    return [...missing, ...list].filter((app) => app.name.toLowerCase().includes(needle));
  }, [apps, chosen, query]);

  const toggle = (path: string) =>
    onChange(chosen.includes(path) ? chosen.filter((item) => item !== path) : [...chosen, path]);

  return (
    <div className="flex min-h-52 flex-1 flex-col">
      <label className="relative mx-5 mt-3 block">
        <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-fg-3" aria-hidden />
        <input
          autoFocus={focusSearch}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("Search apps")}
          aria-label={t("Search apps")}
          spellCheck={false}
          className={clsx(inputClass, "w-full pr-3 pl-8")}
        />
      </label>
      <ul className="thin-scroll mt-2 min-h-0 flex-1 px-3 pb-2">
        {error && (
          <li role="alert" className="selectable px-2 py-2 text-[0.8125rem] text-bad">
            {fromBackend(error)}
          </li>
        )}
        {!apps && !error && <li className="px-2 py-2 text-[0.8125rem] text-fg-3">{t("Looking for apps")}</li>}
        {apps && shown.length === 0 && <li className="px-2 py-2 text-[0.8125rem] text-fg-3">{t("No app matches.")}</li>}
        {shown.map((app) => {
          const on = chosen.includes(app.path);
          return (
            <li key={app.path}>
              <button
                type="button"
                onClick={() => toggle(app.path)}
                role="checkbox"
                aria-checked={on}
                className={clsx(
                  "flex w-full items-center gap-3 rounded-md px-2 py-1.5 text-left transition-colors duration-150",
                  on ? "bg-accent/8" : "hover:bg-bg-3",
                )}
              >
                <Monogram name={app.name} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[0.8125rem]">{app.name}</span>
                  <span className={clsx("block text-[0.71875rem]", app.proxyAware ? "text-fg-3" : "text-warn")}>
                    {app.proxyAware ? t("Works with Netwend") : t("May ignore the route")}
                  </span>
                </span>
                <span
                  className={clsx(
                    "grid size-4 place-items-center rounded-[4px] transition-colors",
                    on ? "bg-accent text-on-accent" : "shadow-[inset_0_0_0_1px_var(--color-line-2)]",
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
