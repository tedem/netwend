import { Rows } from "../../components/rows";
import { CopyButton, Mono, SectionLabel } from "../../components/ui";
import { modeNames } from "../../describe";
import { fromBackend, t } from "../../i18n";
import type { Snapshot, WarpStatus } from "../../types";

/** What runs, and where Netwend keeps its files. */
export function Installation({ snapshot, warp }: { snapshot: Snapshot; warp: WarpStatus | null }) {
  const { engine } = snapshot;
  return (
    <section>
      <SectionLabel>{t("This installation")}</SectionLabel>
      <Rows>
        <Fact
          term={t("Engine")}
          value={
            engine.state === "running"
              ? t("Running {profile} ({mode})", { profile: engine.profile, mode: t(modeNames[engine.mode]) })
              : t("Stopped")
          }
        />
        {engine.state === "running" && engine.proxy && <Fact term={t("Listening on")} value={engine.proxy} mono copy />}
        <Fact term={t("Adapter")} value={snapshot.adapter} mono />
        {warp && (
          <Fact
            // The built-in client is Netwend Tunnel, as Connection calls it.
            term={warp.mode === "built-in" ? t("Netwend Tunnel") : "Cloudflare WARP"}
            value={fromBackend(warp.status)}
            note={
              warp.connected
                ? warp.turnedOnByNetwend
                  ? t("Turned on by Netwend; disconnecting puts the old settings back.")
                  : t("Turned on by you, or by WARP itself.")
                : undefined
            }
          />
        )}
        <Fact
          term={t("Config file")}
          value={snapshot.configPath}
          mono
          copy
          note={snapshot.configExists ? undefined : t("Not created yet; defaults are in use.")}
        />
        <Fact term={t("State file")} value={snapshot.statePath} mono copy />
      </Rows>
    </section>
  );
}

function Fact({ term, value, mono, copy, note }: { term: string; value: string; mono?: boolean; copy?: boolean; note?: string }) {
  return (
    <div className="flex min-h-10 items-center gap-4 px-3 py-1.5">
      <span className="w-28 shrink-0 text-[0.78125rem] text-fg-3">{term}</span>
      <span className="min-w-0 flex-1">
        {mono ? <Mono className="block truncate">{value}</Mono> : <span className="selectable text-[0.8125rem]">{value}</span>}
        {note && <span className="block text-[0.71875rem] text-fg-3">{note}</span>}
      </span>
      {copy && <CopyButton value={value} label={t("Copy: {term}", { term })} />}
    </div>
  );
}
