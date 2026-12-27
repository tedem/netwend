import { useState } from "react";
import { errorMessage } from "../../api";
import { AppList } from "../../components/AppPicker";
import { Dialog, DialogActions } from "../../components/Dialog";
import { Button } from "../../components/ui";
import { fromBackend, t } from "../../i18n";
import type { Backend } from "../../types";

/** Picks the chosen apps. */
export function AppsDialog({
  backend,
  open,
  chosen,
  running,
  onClose,
  onSave,
}: {
  backend: Backend;
  open: boolean;
  chosen: string[];
  /** The chosen apps are connected now. */
  running: boolean;
  onClose(): void;
  onSave(paths: string[]): Promise<void>;
}) {
  const [apps, setApps] = useState<string[]>(chosen);
  const [wasOpen, setWasOpen] = useState(open);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Start from the current list each time the dialog opens.
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setApps(chosen);
      setError(null);
    }
  }

  async function save() {
    setSaving(true);
    setError(null);
    try {
      await onSave(apps);
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog wide closeButton open={open} busy={saving} title={t("Chosen apps")} onClose={onClose}>
      <AppList backend={backend} chosen={apps} onChange={setApps} focusSearch />
      {error && (
        <p role="alert" className="selectable px-5 pb-2 text-[0.78125rem] text-bad">
          {fromBackend(error)}
        </p>
      )}
      <DialogActions
        note={running ? t("The new list counts the next time you open the apps from here.") : t("Choose one or more, such as Google Chrome.")}
      >
        <Button variant="ghost" disabled={saving} onClick={onClose}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" busy={saving} disabled={apps.length === 0} onClick={() => void save()}>
          {t("Save")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
