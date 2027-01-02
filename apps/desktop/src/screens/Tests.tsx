import { Segmented } from "../components/controls";
import { Page } from "../components/ui";
import { t } from "../i18n";
import type { Through } from "../hooks/useNetwork";
import { useKept } from "../kept";
import type { Backend } from "../types";
import { LoadTest } from "./tests/LoadTest";
import { OneSite } from "./tests/OneSite";
import { ThisConnection } from "./tests/ThisConnection";

type Tab = "connection" | "site" | "load";

/** Everything Netwend can measure on demand. None of it changes a setting. */
export function Tests({ backend, route, through, sites }: { backend: Backend; route: string; /** What stands between websites and this computer. */ through: Through; sites: string[] }) {
  const [tab, setTab] = useKept<Tab>("tests.tab", "connection");
  return (
    <Page title={t("Tests")}>
      <div className="mb-8 flex justify-center">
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
        <ThisConnection backend={backend} through={through} />
      ) : tab === "site" ? (
        <OneSite backend={backend} route={route} sites={sites} />
      ) : (
        <LoadTest backend={backend} route={route} />
      )}
    </Page>
  );
}
