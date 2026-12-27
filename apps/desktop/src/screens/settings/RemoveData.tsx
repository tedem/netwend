import { FolderX } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "../../api";
import { Rows } from "../../components/rows";
import { Button, Mono, SectionLabel } from "../../components/ui";
import { bytes } from "../../format";
import { fromBackend, t } from "../../i18n";
import { platform } from "../../platform";
import type { Backend, Snapshot, StoredFolder } from "../../types";

type Removal =
  | { step: "idle" }
  | { step: "checking" }
  | { step: "confirm"; folders: StoredFolder[] }
  | { step: "removing"; folders: StoredFolder[] }
  | { step: "empty" }
  | { step: "removed" };

/** What deleting the files leaves behind, and how to remove the app itself on this system. */
function whatStays(): string {
  switch (platform()) {
    case "macos":
      return t("Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, move it to the Trash.");
    case "windows":
      return t("Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, uninstall it in Windows Settings, under Apps.");
    case "linux":
      return t("Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, uninstall its package.");
  }
}

/** Deletes Netwend's files after showing exactly what goes. */
export function RemoveData({
  backend,
  onSnapshot,
  onRemoved,
}: {
  backend: Backend;
  onSnapshot(snapshot: Snapshot): void;
  /** The files are gone: What the window remembers of them goes too. */
  onRemoved(): void;
}) {
  const [removal, setRemoval] = useState<Removal>({ step: "idle" });
  const [error, setError] = useState<string | null>(null);

  async function review() {
    setError(null);
    setRemoval({ step: "checking" });
    try {
      const folders = await backend.storedData();
      setRemoval(folders.length ? { step: "confirm", folders } : { step: "empty" });
    } catch (caught) {
      setError(errorMessage(caught));
      setRemoval({ step: "idle" });
    }
  }

  async function remove(folders: StoredFolder[]) {
    setError(null);
    setRemoval({ step: "removing", folders });
    try {
      onSnapshot(await backend.removeData());
      setRemoval({ step: "removed" });
      onRemoved();
    } catch (caught) {
      setError(errorMessage(caught));
      setRemoval({ step: "confirm", folders });
    }
  }

  const listed = removal.step === "confirm" || removal.step === "removing" ? removal.folders : null;
  const problem = error && (
    <p role="alert" className="selectable mt-2 w-full text-[0.75rem] text-bad">
      {fromBackend(error)}
    </p>
  );

  return (
    <section>
      <SectionLabel>{t("Netwend's files")}</SectionLabel>
      <Rows>
        {listed ? (
          <div className="p-3">
            <p className="text-[0.8125rem]">{t("These folders and everything in them will be deleted:")}</p>
            <ul className="mt-2">
              {listed.map((folder) => (
                <li key={folder.path} className="flex h-8 items-center justify-between gap-4">
                  <Mono className="truncate">{folder.path}</Mono>
                  <span className="shrink-0 font-mono text-[0.75rem] text-fg-3 tabular">{bytes(folder.bytes)}</span>
                </li>
              ))}
            </ul>
            <p className="mt-2 max-w-[64ch] text-[0.78125rem] text-fg-3">{whatStays()}</p>
            {problem}
            <div className="mt-3 flex gap-2">
              <Button variant="danger" className="bg-bad/10" busy={removal.step === "removing"} onClick={() => void remove(listed)}>
                {removal.step === "removing" ? t("Deleting") : t("Delete files")}
              </Button>
              <Button
                variant="ghost"
                disabled={removal.step === "removing"}
                onClick={() => {
                  setError(null);
                  setRemoval({ step: "idle" });
                }}
              >
                {t("Cancel")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex min-h-12 flex-wrap items-center justify-between gap-3 px-3 py-2">
            <p className="max-w-[56ch] text-[0.78125rem] text-fg-2" role="status">
              {removal.step === "removed"
                ? t("Netwend's files are deleted. It's running with default settings.")
                : removal.step === "empty"
                  ? t("Netwend has no files on this computer.")
                  : t("Settings, and files left by earlier versions. You'll see the list before anything is deleted.")}
            </p>
            {removal.step !== "removed" && removal.step !== "empty" && (
              <Button size="sm" busy={removal.step === "checking"} onClick={() => void review()}>
                <FolderX className="size-3.5" aria-hidden />
                {t("Remove Netwend's files")}
              </Button>
            )}
            {problem}
          </div>
        )}
      </Rows>
    </section>
  );
}
