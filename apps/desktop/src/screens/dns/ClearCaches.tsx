import clsx from "clsx";
import { Check, Eraser } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "../../api";
import { Dialog, DialogButtons } from "../../components/Dialog";
import { Rows } from "../../components/rows";
import { Button, SectionLabel } from "../../components/ui";
import { shortClock } from "../../format";
import { fromBackend, plural, t } from "../../i18n";
import { useKept } from "../../kept";
import { platform } from "../../platform";
import type { Backend, NetworkCache } from "../../types";

const caches: NetworkCache[] = ["dns", "neighbors"];

function cacheTitle(cache: NetworkCache): string {
  return cache === "dns" ? t("DNS cache") : t("Local network cache");
}

function cacheHint(cache: NetworkCache): string {
  return cache === "dns"
    ? t("Names already looked up. Clear it after changing DNS servers, or when a site still goes to an old address.")
    : t("Addresses of devices on your network, such as the router (ARP). Clear it after changing routers or networks. Connections may pause for a moment.");
}

/** What the system asks before it lets the caches be cleared. */
function asksFirst(): { short: string; long: string } {
  switch (platform()) {
    case "macos":
      return {
        short: t("Caches fill again on their own, so there's nothing to undo. macOS asks for your password."),
        long: t("This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. macOS asks for your administrator password first."),
      };
    case "windows":
      return {
        short: t("Caches fill again on their own, so there's nothing to undo. Windows may ask to allow the change."),
        long: t("This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. Windows may ask to allow the change first."),
      };
    case "linux":
      return {
        short: t("Caches fill again on their own, so there's nothing to undo. The system may ask for your password."),
        long: t("This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. The system may ask for your administrator password first."),
      };
  }
}

/** How each cache is cleared on this system, in a sentence. */
function howCleared(cache: NetworkCache): string {
  const system = platform();
  if (cache === "dns") {
    if (system === "macos") {
      return t("Netwend runs dscacheutil -flushcache and restarts mDNSResponder, the part of macOS that looks up names. Every name this computer has looked up is forgotten.");
    }
    if (system === "windows") return t("Netwend runs ipconfig /flushdns. Every name this computer has looked up is forgotten.");
    return t("Netwend asks the system's resolver to empty its cache. Every name this computer has looked up is forgotten.");
  }
  if (system === "macos") {
    return t("Netwend runs arp -a -d, which deletes every entry in the table that links addresses on your network to devices, the router included.");
  }
  if (system === "windows") {
    return t("Netwend runs netsh interface ip delete arpcache, which deletes every entry in the table that links addresses on your network to devices, the router included.");
  }
  return t("Netwend deletes every entry in the table that links addresses on your network to devices, the router included.");
}

/** What follows once a cache is cleared. */
function whatFollows(cache: NetworkCache): string[] {
  return cache === "dns"
    ? [
        t("The next visit to each site asks the DNS server again, so the first page or app connection can take a few milliseconds to a second longer."),
        t("Sites that moved to a new address are found at the new one."),
        t("Connections already open, such as a call or a download, carry on."),
      ]
    : [
        t("This computer asks again which device has each address; for a moment, usually under a second, traffic may pause."),
        t("A game, call, or stream may stutter briefly; downloads carry on."),
        t("Useful after changing routers or networks, or when a device on your network can't be reached."),
      ];
}

/** Clears the operating system's network caches. Nothing needs undoing: They fill again on their own. */
export function ClearCaches({ backend }: { backend: Backend }) {
  const [chosen, setChosen] = useState<NetworkCache[]>(["dns"]);
  const [busy, setBusy] = useKept("caches.busy", false);
  const [cleared, setCleared] = useKept<{ caches: NetworkCache[]; at: number } | null>("caches.cleared", null);
  const [error, setError] = useKept<string | null>("caches.error", null);
  const [confirming, setConfirming] = useState(false);

  const toggle = (id: NetworkCache) => setChosen((list) => (list.includes(id) ? list.filter((item) => item !== id) : [...list, id]));

  async function clear() {
    setConfirming(false);
    setBusy(true);
    setError(null);
    try {
      setCleared({ caches: await backend.flushCaches(chosen), at: Date.now() });
    } catch (caught) {
      setError(errorMessage(caught));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section>
      <SectionLabel>{t("Network caches")}</SectionLabel>
      <Rows>
        {caches.map((cache) => {
          const on = chosen.includes(cache);
          return (
            <label key={cache} className="flex cursor-default items-start gap-3 px-3 py-2.5 hover:bg-bg-2/60">
              <input type="checkbox" checked={on} onChange={() => toggle(cache)} disabled={busy} className="peer sr-only" />
              <span
                aria-hidden
                className={clsx(
                  "mt-0.5 grid size-4 shrink-0 place-items-center rounded-[4px] transition-colors peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-focus",
                  on ? "bg-accent text-on-accent" : "shadow-[inset_0_0_0_1px_var(--color-line-2)]",
                )}
              >
                {on && <Check className="size-3" strokeWidth={3} />}
              </span>
              <span className="min-w-0">
                <span className="block text-[0.8125rem]">{cacheTitle(cache)}</span>
                <span className="block max-w-[70ch] text-[0.75rem] text-fg-3">{cacheHint(cache)}</span>
              </span>
              {cleared?.caches.includes(cache) && (
                <span className="ml-auto shrink-0 self-center text-[0.75rem] text-ok" role="status">
                  {t("Cleared {time}", { time: shortClock(cleared.at) })}
                </span>
              )}
            </label>
          );
        })}
        <div className="flex min-h-12 flex-wrap items-center justify-between gap-3 px-3 py-2">
          <p className="text-[0.75rem] text-fg-3">{asksFirst().short}</p>
          <Button size="sm" busy={busy} disabled={chosen.length === 0} onClick={() => setConfirming(true)}>
            {!busy && <Eraser className="size-3.5" aria-hidden />}
            {busy ? t("Clearing") : t("Clear caches")}
          </Button>
          {error && (
            <p role="alert" className="selectable w-full text-[0.75rem] text-bad">
              {fromBackend(error)}
            </p>
          )}
        </div>
      </Rows>
      <ConfirmClear open={confirming} caches={chosen} onConfirm={() => void clear()} onCancel={() => setConfirming(false)} />
    </section>
  );
}

/** Says, before anything runs, exactly what clearing the chosen caches does and what follows. */
function ConfirmClear({ open, caches, onConfirm, onCancel }: { open: boolean; caches: NetworkCache[]; onConfirm(): void; onCancel(): void }) {
  return (
    <Dialog
      alert
      wide
      open={open}
      onClose={onCancel}
      title={plural(caches.length, "Clear this network cache?", "Clear these network caches?")}
      description={<p>{asksFirst().long}</p>}
    >
      <div className="thin-scroll mt-4 min-h-0 space-y-3 px-5">
        {caches.map((cache) => (
          <div key={cache} className="rounded-lg bg-bg-1 p-3 shadow-[inset_0_0_0_1px_var(--color-line)]">
            <h3 className="text-[0.8125rem] font-medium">{cacheTitle(cache)}</h3>
            <p className="mt-1 text-[0.75rem] leading-relaxed text-fg-2">{howCleared(cache)}</p>
            <p className="mt-2 text-[0.71875rem] font-medium text-fg-3">{t("What happens next")}</p>
            <ul className="mt-1 space-y-1">
              {whatFollows(cache).map((line) => (
                <li key={line} className="flex gap-2 text-[0.75rem] leading-relaxed text-fg-2">
                  <span aria-hidden className="mt-[7px] size-1 shrink-0 rounded-full bg-fg-3" />
                  {line}
                </li>
              ))}
            </ul>
          </div>
        ))}
        <p className="text-[0.75rem] leading-relaxed text-fg-3">
          {t("Nothing is deleted from your files, browsers, or apps, and no setting needs putting back.")}
        </p>
      </div>
      <DialogButtons>
        <Button variant="ghost" onClick={onCancel}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" onClick={onConfirm}>
          <Eraser className="size-3.5" aria-hidden />
          {t("Clear caches")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
