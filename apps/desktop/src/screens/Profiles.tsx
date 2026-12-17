import clsx from "clsx";
import { AppWindow, ArrowLeftRight, Cloud, Network, Plus, Star, Trash2, type LucideIcon } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { errorMessage } from "../api";
import { AppList, Dialog, DialogActions } from "../components/AppPicker";
import { Button, Mono, PageHeader, StatusDot, Tooltip } from "../components/ui";
import { enabledApps, nameList, profileKind, profileSummary, tunnelAvailable } from "../describe";
import type { Backend, Profile, Route, Snapshot } from "../types";
import { palette } from "../palette";
import { t } from "../i18n";
import { warpAvailable } from "../components/WarpTermsDialog";
import { viaName } from "../status";

interface Props {
  snapshot: Snapshot;
  backend: Backend;
  pending: boolean;
  onSnapshot(snapshot: Snapshot): void;
  onUse(name: string): void;
  onStart(profile: string, label: string): void;
  onStop(): void;
}

export const profileIcon = (profile: Profile): LucideIcon =>
  profile.mode === "direct"
    ? ArrowLeftRight
    : profile.mode === "application"
      ? AppWindow
      : profile.route === "warp"
        ? Cloud
        : Network;

const isRunning = (snapshot: Snapshot, profile: Profile) =>
  snapshot.engine.state === "running" && snapshot.engine.profile === profile.name;

export function Profiles({ snapshot, backend, pending, onSnapshot, onUse, onStart, onStop }: Props) {
  const running = snapshot.profiles.find((profile) => isRunning(snapshot, profile));
  const [selected, setSelected] = useState(running?.name ?? snapshot.activeProfile);
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<Profile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const profile = snapshot.profiles.find((candidate) => candidate.name === selected) ?? snapshot.profiles[0];

  async function remove(name: string) {
    setError(null);
    try {
      onSnapshot(await backend.deleteProfile(name));
      setSelected(snapshot.activeProfile === name ? "default" : snapshot.activeProfile);
    } catch (caught) {
      setError(errorMessage(caught));
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col px-6 pt-5 pb-6">
      <PageHeader
        title={t("Profiles")}
        description={t("How Netwend carries traffic: every app or only the ones you choose, through its proxy or through WARP.")}
        actions={
          <Button variant="primary" onClick={() => setCreating(true)}>
            <Plus className="size-3.5" aria-hidden />
            {t("New profile")}
          </Button>
        }
      />

      <div className="flex min-h-0 flex-1 gap-4">
        <ul aria-label={t("Profiles")} className="quiet-scroll flex w-[248px] shrink-0 flex-col gap-0.5">
          {snapshot.profiles.map((candidate) => {
            const Icon = profileIcon(candidate);
            const here = candidate.name === profile?.name;
            const on = isRunning(snapshot, candidate);
            return (
              <li key={candidate.name} className="relative">
                {here && (
                  <motion.span
                    layoutId="profile-here"
                    className="absolute inset-0 rounded-lg bg-bg-2 shadow-[inset_0_0_0_1px_var(--color-line-2)]"
                    transition={{ type: "spring", stiffness: 520, damping: 42 }}
                  />
                )}
                <button
                  aria-current={here ? "true" : undefined}
                  onClick={() => setSelected(candidate.name)}
                  className={clsx(
                    "relative flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left transition-colors duration-150",
                    !here && "hover:bg-bg-1",
                  )}
                >
                  <Icon
                    className={clsx("size-4 shrink-0", here ? "text-accent" : "text-fg-3")}
                    strokeWidth={1.75}
                    aria-hidden
                  />
                  <span className="min-w-0 flex-1">
                    <span className="flex items-center gap-1.5">
                      <span className="truncate text-[13px]">{candidate.name}</span>
                      {candidate.name === snapshot.activeProfile && (
                        <Star className="size-3 shrink-0 fill-fg-3 text-fg-3" aria-label={t("Default")} />
                      )}
                    </span>
                    <span className="block truncate text-[11.5px] text-fg-3">
                      {candidate.mode === "application" ? nameList(enabledApps(candidate)) : profileKind(candidate)}
                    </span>
                  </span>
                  {on && (
                    <>
                      <StatusDot color={palette.ok} size={6} pulse />
                      <span className="sr-only">{t("On")}</span>
                    </>
                  )}
                </button>
              </li>
            );
          })}
        </ul>

        <section
          aria-live="polite"
          className="quiet-scroll min-w-0 flex-1 rounded-xl bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)]"
        >
          <AnimatePresence mode="wait" initial={false}>
            {profile && (
              <motion.div
                key={profile.name}
                initial={{ opacity: 0, x: 6 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
                className="flex min-h-full flex-col p-5"
              >
                <Detail
                  profile={profile}
                  snapshot={snapshot}
                  pending={pending}
                  error={error}
                  onUse={onUse}
                  onStart={onStart}
                  onStop={onStop}
                  onEdit={() => setEditing(profile)}
                  onDelete={() => void remove(profile.name)}
                />
              </motion.div>
            )}
          </AnimatePresence>
        </section>
      </div>

      <NewProfile
        open={creating}
        snapshot={snapshot}
        backend={backend}
        onClose={() => setCreating(false)}
        onCreated={(next, name) => {
          onSnapshot(next);
          setSelected(name);
          setCreating(false);
        }}
      />
      <EditApps
        profile={editing}
        backend={backend}
        onClose={() => setEditing(null)}
        onSaved={(next) => {
          onSnapshot(next);
          setEditing(null);
        }}
      />
    </div>
  );
}

function Detail({
  profile,
  snapshot,
  pending,
  error,
  onUse,
  onStart,
  onStop,
  onEdit,
  onDelete,
}: {
  profile: Profile;
  snapshot: Snapshot;
  pending: boolean;
  error: string | null;
  onUse(name: string): void;
  onStart(profile: string, label: string): void;
  onStop(): void;
  onEdit(): void;
  onDelete(): void;
}) {
  const Icon = profileIcon(profile);
  const on = isRunning(snapshot, profile);
  const custom = profile.mode === "application";
  const isDefault = profile.name === snapshot.activeProfile;
  const needsWarp =
    (profile.route === "warp" && !warpAvailable(snapshot, profile.mode)) || (profile.route === "tunnel" && !tunnelAvailable(snapshot));
  const startable = profile.mode !== "rule-based" && !needsWarp;
  const someRunning = snapshot.engine.state === "running";
  const [confirming, setConfirming] = useState(false);

  const facts: [string, string][] = [
    [t("Route"), profile.mode === "direct" ? t("None") : viaName(snapshot, profile)],
    [t("Reaches"), profile.mode === "application" ? t("Chosen apps") : profile.mode === "direct" ? t("Nothing") : t("Whole computer")],
    [
      t("Voice"),
      profile.mode === "direct"
        ? t("Direct")
        : profile.route === "warp" && profile.mode === "global"
          ? t("Carried")
          : t("Direct"),
    ],
  ];

  return (
    <>
      <div className="flex items-start gap-3">
        <span className="grid size-10 shrink-0 place-items-center rounded-lg bg-bg-3 text-accent shadow-[inset_0_0_0_1px_var(--color-line)]">
          <Icon className="size-[18px]" strokeWidth={1.75} aria-hidden />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="flex items-center gap-2 text-[18px] leading-6 font-medium tracking-[-0.02em]">
            <span className="truncate">{profile.name}</span>
            {on && (
              <span className="inline-flex items-center gap-1.5 rounded-full bg-ok/10 px-2 py-0.5 text-[11px] font-medium text-ok">
                <StatusDot color={palette.ok} size={5} />
                {t("On")}
              </span>
            )}
          </h2>
          <p className="text-[12px] text-fg-3">{profileKind(profile)}</p>
        </div>
      </div>

      <p className="mt-4 max-w-[60ch] text-[13px] text-fg-2">{profileSummary(profile, snapshot)}</p>

      <dl className="mt-5 grid grid-cols-3 gap-px overflow-hidden rounded-lg bg-line">
        {facts.map(([term, value]) => (
          <div key={term} className="bg-bg-1 px-3 py-2.5">
            <dt className="text-[11px] text-fg-3">{term}</dt>
            <dd className="mt-0.5 text-[13px]">{value}</dd>
          </div>
        ))}
      </dl>

      {custom && (
        <div className="mt-5">
          <div className="mb-2 flex items-center justify-between">
            <h3 className="text-[12px] font-medium text-fg-3">{t("Apps")}</h3>
            <Button size="sm" variant="ghost" onClick={onEdit}>
              {t("Edit apps")}
            </Button>
          </div>
          <ul className="flex flex-col">
            {profile.apps.map((app) => (
              <li key={app.executable} className={clsx("flex h-9 items-center gap-3 border-t border-line first:border-t-0", !app.enabled && "opacity-50")}>
                <AppWindow className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} aria-hidden />
                <span className="w-32 shrink-0 truncate text-[13px]">{app.name}</span>
                <Mono className="min-w-0 truncate text-[11.5px] text-fg-3">{app.executable}</Mono>
              </li>
            ))}
          </ul>
        </div>
      )}

      {error && <p className="selectable mt-4 rounded-md bg-bad/8 px-3 py-2 text-[12.5px] text-bad">{error}</p>}

      <div className="mt-auto flex flex-wrap items-center gap-2 pt-6">
        {profile.mode !== "direct" &&
          (on ? (
            <Button onClick={onStop} disabled={pending}>
              {t("Disconnect")}
            </Button>
          ) : (
            <Tooltip
              text={
                needsWarp
                  ? t("Install Cloudflare WARP first")
                  : profile.mode === "rule-based"
                    ? t("Rules aren't available yet")
                    : someRunning
                      ? t("Stops what runs now first")
                      : t("Starts this profile")
              }
            >
              <Button
                variant="primary"
                disabled={!startable || pending}
                onClick={() => onStart(profile.name, t("Starting {name}", { name: profile.name }))}
              >
                {someRunning ? t("Switch to this") : t("Connect")}
              </Button>
            </Tooltip>
          ))}
        {isDefault ? (
          <Tooltip text={t("What netwend start uses")}>
            <span className="inline-flex h-8 items-center gap-1.5 px-2 text-[12.5px] text-fg-3">
              <Star className="size-3.5 fill-fg-3" aria-hidden />
              {t("Default")}
            </span>
          </Tooltip>
        ) : (
          <Button variant="ghost" onClick={() => onUse(profile.name)}>
            {t("Make default")}
          </Button>
        )}
        {custom && (
          <span className="ml-auto">
            {confirming ? (
              <span className="flex items-center gap-1.5">
                <span className="text-[12px] text-fg-3">{t("Delete {name}?", { name: profile.name })}</span>
                <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
                  {t("Keep")}
                </Button>
                <Button size="sm" variant="danger" onClick={onDelete} disabled={on}>
                  {t("Delete")}
                </Button>
              </span>
            ) : (
              <Tooltip text={on ? t("Disconnect it first") : t("Delete profile")}>
                <Button variant="danger" size="sm" disabled={on} onClick={() => setConfirming(true)} aria-label={t("Delete {name}", { name: profile.name })}>
                  <Trash2 className="size-3.5" aria-hidden />
                </Button>
              </Tooltip>
            )}
          </span>
        )}
      </div>
    </>
  );
}

const routes: { route: Route; title: string; note: string; icon: LucideIcon }[] = [
  { route: "warp", title: "WARP", note: "Through Cloudflare WARP", icon: Cloud },
  { route: "direct", title: "Proxy", note: "Through Netwend's proxy", icon: Network },
];

function NewProfile({
  open,
  snapshot,
  backend,
  onClose,
  onCreated,
}: {
  open: boolean;
  snapshot: Snapshot;
  backend: Backend;
  onClose(): void;
  onCreated(snapshot: Snapshot, name: string): void;
}) {
  const [name, setName] = useState("");
  const [route, setRoute] = useState<Route>(warpAvailable(snapshot, "application") ? "warp" : "direct");
  const [apps, setApps] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function create() {
    setSaving(true);
    setError(null);
    try {
      const chosenName = name.trim();
      onCreated(await backend.createProfile(chosenName, route, apps), chosenName);
      setName("");
      setApps([]);
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} title={t("New profile")} onClose={onClose}>
      <div className="flex flex-col gap-3 px-5 pt-3">
        <label className="flex flex-col gap-1.5">
          <span className="text-[12px] text-fg-3">{t("Name")}</span>
          <input
            value={name}
            onChange={(event) => setName(event.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"))}
            placeholder="discord-warp"
            autoFocus
            spellCheck={false}
            className="h-8 rounded-md bg-bg-0 px-2.5 font-mono text-[12.5px] text-fg shadow-[inset_0_0_0_1px_var(--color-line)] outline-none placeholder:text-fg-3 focus:shadow-[inset_0_0_0_1px_rgb(139_157_255/0.6)]"
          />
        </label>
        <div role="radiogroup" aria-label={t("Route")} className="flex gap-1 rounded-lg bg-bg-0 p-1 shadow-[inset_0_0_0_1px_var(--color-line)]">
          {routes.map((option) => {
            const on = route === option.route;
            const Icon = option.icon;
            const unavailable = option.route === "warp" && !warpAvailable(snapshot, "application");
            return (
              <button
                key={option.route}
                type="button"
                role="radio"
                aria-checked={on}
                disabled={unavailable}
                onClick={() => setRoute(option.route)}
                className={clsx(
                  "relative flex flex-1 items-center gap-2.5 rounded-md px-3 py-2 text-left transition-colors disabled:opacity-45",
                  on ? "text-fg" : "text-fg-2 hover:text-fg",
                )}
              >
                {on && (
                  <motion.span
                    layoutId="new-route"
                    className="absolute inset-0 rounded-md bg-bg-3 shadow-[inset_0_0_0_1px_var(--color-line-2)]"
                    transition={{ type: "spring", stiffness: 520, damping: 40 }}
                  />
                )}
                <Icon className={clsx("relative size-4", on ? "text-accent" : "text-fg-3")} strokeWidth={1.75} aria-hidden />
                <span className="relative">
                  <span className="block text-[13px]">{t(option.title)}</span>
                  <span className="block text-[11.5px] text-fg-3">{unavailable ? t("WARP is not installed") : t(option.note)}</span>
                </span>
              </button>
            );
          })}
        </div>
        <p className="-mb-1 text-[12px] text-fg-3">{t("Apps")}</p>
      </div>
      <AppList backend={backend} chosen={apps} onChange={setApps} />
      {error && <p className="selectable px-5 pb-2 text-[12.5px] text-bad">{error}</p>}
      <DialogActions
        note={
          apps.length === 0
            ? t("Choose at least one app")
            : apps.length === 1
              ? t("{count} app chosen", { count: apps.length })
              : t("{count} apps chosen", { count: apps.length })
        }
      >
        <Button variant="ghost" onClick={onClose}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" busy={saving} disabled={!name.trim() || apps.length === 0} onClick={() => void create()}>
          {t("Create profile")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}

function EditApps({
  profile,
  backend,
  onClose,
  onSaved,
}: {
  profile: Profile | null;
  backend: Backend;
  onClose(): void;
  onSaved(snapshot: Snapshot): void;
}) {
  const [apps, setApps] = useState<string[]>([]);
  const [shownFor, setShownFor] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Start from the profile's own list each time the dialog opens for it.
  if (profile && shownFor !== profile.name) {
    setShownFor(profile.name);
    setApps(profile.apps.map((app) => app.executable));
    setError(null);
  }
  if (!profile && shownFor !== null) setShownFor(null);

  async function save() {
    if (!profile) return;
    setSaving(true);
    setError(null);
    try {
      onSaved(await backend.setProfileApps(profile.name, apps));
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={profile !== null} title={t("Apps in {name}", { name: profile?.name ?? "" })} onClose={onClose}>
      <AppList backend={backend} chosen={apps} onChange={setApps} focusSearch />
      {error && <p className="selectable px-5 pb-2 text-[12.5px] text-bad">{error}</p>}
      <DialogActions note={t("A running profile uses the new list the next time it opens its apps.")}>
        <Button variant="ghost" onClick={onClose}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" busy={saving} disabled={apps.length === 0} onClick={() => void save()}>
          {t("Save")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
