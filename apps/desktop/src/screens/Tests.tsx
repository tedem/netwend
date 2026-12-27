import { Segmented } from "../components/controls";
import { PageHeader } from "../components/ui";
import { t } from "../i18n";
import { useKept } from "../kept";
import type { Backend } from "../types";
import { LoadTest } from "./tests/LoadTest";
import { OneSite } from "./tests/OneSite";
import { ThisConnection } from "./tests/ThisConnection";

type Tab = "connection" | "site" | "load";

/** Everything Netwend can measure on demand. None of it changes a setting. */
export function Tests({ backend, route, sites }: { backend: Backend; route: string; sites: string[] }) {
  const [tab, setTab] = useKept<Tab>("tests.tab", "connection");
  return (
    <div className="px-6 pt-5 pb-8">
      <PageHeader title={t("Tests")} description={t("Look at your connection, a site, or the line itself up close. Nothing here changes a setting.")} />
      <div className="mb-6 flex">
        <Segmented<Tab>
          label={t("What to test")}
          value={tab}
          onChange={setTab}
          options={[
            { value: "connection", label: t("This connection") },
            { value: "site", label: t("A site") },
            { value: "load", label: t("Under load") },
          ]}
        />
      </div>
      {tab === "connection" ? (
        <ThisConnection backend={backend} />
      ) : tab === "site" ? (
        <OneSite backend={backend} route={route} sites={sites} />
      ) : (
        <LoadTest backend={backend} route={route} />
      )}
    </div>
  );
}
