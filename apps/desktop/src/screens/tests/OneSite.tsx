import { Rows } from "../../components/rows";
import { monoInputClass, SectionLabel } from "../../components/ui";
import { t } from "../../i18n";
import { useKept } from "../../kept";
import { defaultHosts } from "../../monitor";
import { siteName } from "../../sites";
import type { Backend } from "../../types";
import { PacketTest } from "./PacketTest";
import { PortsTest } from "./PortsTest";
import { LatencyTest, LookupTest } from "./QuickTests";
import { RouteTest } from "./RouteTest";

/** One site or address, and every test that can be run on it. */
export function OneSite({ backend, route, sites }: { backend: Backend; route: string; sites: string[] }) {
  const [typed, setTyped] = useKept("tests.host", sites[0] ?? defaultHosts[0]);
  // A pasted address counts by its host name; an IP address stays as it is.
  const host = siteName(typed) ?? typed.trim();
  return (
    <div className="flex flex-col gap-5">
      <section>
        <SectionLabel>{t("Site or address")}</SectionLabel>
        <input
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          aria-label={t("Site or address")}
          spellCheck={false}
          autoCapitalize="off"
          className={`${monoInputClass} w-full bg-bg-1 px-2.5`}
        />
        <div className="mt-2 flex flex-wrap items-center gap-1.5">
          {[...new Set([...sites, ...defaultHosts])].map((suggestion) => (
            <button
              key={suggestion}
              type="button"
              onClick={() => setTyped(suggestion)}
              className="rounded-md bg-bg-1 px-2 py-0.5 font-mono text-[0.71875rem] text-fg-2 shadow-[inset_0_0_0_1px_var(--color-line)] transition-colors hover:text-fg"
            >
              {suggestion}
            </button>
          ))}
        </div>
      </section>
      <Rows>
        <LatencyTest backend={backend} host={host} />
        <LookupTest backend={backend} host={host} />
        <RouteTest backend={backend} host={host} route={route} />
        <PacketTest backend={backend} host={host} />
        <PortsTest backend={backend} host={host} />
      </Rows>
    </div>
  );
}
