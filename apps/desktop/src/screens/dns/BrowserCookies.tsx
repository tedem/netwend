import { ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { errorMessage } from "../../api";
import { AppIcon } from "../../components/AppIcon";
import { Rows } from "../../components/rows";
import { Button, SectionLabel } from "../../components/ui";
import { fromBackend, t } from "../../i18n";
import { useKept } from "../../kept";
import type { Backend, CookieBrowser } from "../../types";

/** Where the cookies of this browser are deleted, in a sentence or two. */
function where(way: CookieBrowser["way"]): string {
  switch (way) {
    case "page":
      return t("Opens its page for deleting browsing data, where you choose cookies. If another page opens, look under privacy in its settings.");
    case "browser":
      return t("Opens the browser. Cookies are under privacy in its settings.");
    case "guide":
      return t("In Safari, open Settings, then Privacy, and remove the website data there.");
  }
}

/** Takes people to where each browser deletes its cookies. Netwend deletes none itself. */
export function BrowserCookies({ backend }: { backend: Backend }) {
  const [browsers, setBrowsers] = useKept<CookieBrowser[]>("cookies.browsers", []);
  const [opening, setOpening] = useState<string | null>(null);
  const [failed, setFailed] = useState<{ path: string; message: string } | null>(null);

  useEffect(() => {
    // Without the list there is nothing to offer: The section stays away.
    backend.cookieBrowsers().then(setBrowsers, () => undefined);
  }, [backend, setBrowsers]);

  async function open(path: string) {
    setOpening(path);
    setFailed(null);
    try {
      await backend.openCookiePage(path);
    } catch (caught) {
      setFailed({ path, message: errorMessage(caught) });
    } finally {
      setOpening(null);
    }
  }

  if (browsers.length === 0) return null;
  return (
    <section className="mt-9">
      <SectionLabel>{t("Browser cookies")}</SectionLabel>
      <Rows>
        {browsers.map(({ name, path, way }) => (
          <div key={path} className="flex items-center gap-3 px-5 py-3.5">
            <AppIcon backend={backend} name={name} path={path} className="size-7" />
            <div className="min-w-0 flex-1">
              <p className="text-[0.8125rem]">{name}</p>
              <p className="max-w-[70ch] text-[0.75rem] text-fg-3">{where(way)}</p>
              {failed?.path === path && (
                <p role="alert" className="selectable text-[0.75rem] text-bad">
                  {fromBackend(failed.message)}
                </p>
              )}
            </div>
            {way !== "guide" && (
              <Button size="sm" aria-label={t("Open {name}", { name })} busy={opening === path} disabled={opening !== null} onClick={() => void open(path)}>
                {opening !== path && <ExternalLink className="size-3.5" aria-hidden />}
                {t("Open browser")}
              </Button>
            )}
          </div>
        ))}
        <p className="px-5 py-3.5 text-[0.75rem] text-fg-3">
          {t("Netwend deletes no cookies itself: You do that in the browser, for each of its profiles. Most sites then ask you to sign in again.")}
        </p>
      </Rows>
    </section>
  );
}
