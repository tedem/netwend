import clsx from "clsx";
import { Crosshair, Plus, RotateCw } from "lucide-react";
import { useId, useRef, useState, type FormEvent, type PointerEvent, type RefObject } from "react";
import { Popover, PopoverHead } from "../../components/Popover";
import { Button, CopyButton, IconButton, inputClass, StatusDot } from "../../components/ui";
import { clock, ms } from "../../format";
import { HISTORY, type Checked, type History } from "../../hooks/useConnectionCheck";
import { fromBackend, t } from "../../i18n";
import { palette } from "../../palette";
import { typical } from "../../pulse";
import { EXAMPLE_SITES, MOST_SITES, siteName } from "../../sites";
import type { ConnectionCheck } from "../../types";

interface Checks {
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  onCheck(): void;
  /** Opens the tests on a host. */
  onTest(host: string): void;
}

/** The sites the user added, each with how long it takes to answer. */
export function Sites({ sites, onSites, ...checks }: Checks & { /** Null until the settings are read. */ sites: string[] | null; onSites(sites: string[]): void }) {
  if (!sites) return null;
  return (
    <div className="flex flex-wrap items-center justify-center gap-x-1 gap-y-0.5">
      {sites.map((site) => (
        <Site key={site} name={site} {...checks} onRemove={() => onSites(sites.filter((other) => other !== site))} />
      ))}
      {sites.length < MOST_SITES && <AddSite sites={sites} onAdd={(site) => onSites([...sites, site])} />}
    </div>
  );
}

function Site({ name, onRemove, ...checks }: Checks & { name: string; onRemove(): void }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const target = checks.check?.targets.find((candidate) => candidate.name === name);
  return (
    <>
      <button
        ref={button}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={clsx("flex h-8 max-w-[280px] items-center rounded-full px-3 text-[0.8125rem] transition-colors hover:bg-fill", open && "bg-fill")}
      >
        <StatusDot color={!target ? palette.fg3 : target.ok ? palette.on : palette.bad} size={7} />
        <span className="ml-2 min-w-0 truncate text-fg-2">{name}</span>
        <span className={clsx("ml-1.5 shrink-0 font-medium tabular", target && !target.ok && "text-bad")}>
          {!target ? <span className="text-fg-3">...</span> : target.ok ? (target.ms === null ? t("Answers") : ms(target.ms)) : t("No answer")}
        </span>
      </button>
      <Details open={open} anchor={button} name={name} onClose={() => setOpen(false)} onRemove={onRemove} {...checks} />
    </>
  );
}

/** What the last checks of a site, or of the wider internet, found. */
export function Details({
  open,
  anchor,
  name,
  check,
  history,
  checking,
  onCheck,
  onTest,
  onRemove,
  onClose,
}: Checks & {
  open: boolean;
  anchor: RefObject<HTMLElement | null>;
  /** The target's name in the check. */
  name: string;
  onRemove?: () => void;
  onClose(): void;
}) {
  const [pointed, setPointed] = useState<Checked | null>(null);
  const target = check?.targets.find((candidate) => candidate.name === name);
  const past = history[name] ?? [];
  const times = past.flatMap((entry) => (entry.ms === null ? [] : [entry.ms]));
  const title = name === "Internet" ? t("Internet") : name;
  const middle = typical(past);
  const last = past.at(-1);
  // The bar pointed at, or else the newest answer.
  const shown = pointed ?? last ?? (target && check ? { at: check.checkedAt, ms: target.ms } : null);
  const facts: [term: string, value: string, copy?: string][] =
    target && check
      ? [
          [t("Host"), target.host, t("Copy host")],
          [t("Sent"), check.path === "proxy" ? t("Through Netwend") : t("Directly")],
          [t("Result"), target.ok ? t("HTTPS answered") : target.error ? fromBackend(target.error) : t("No answer")],
        ]
      : [];
  const range: [term: string, value: number][] =
    times.length > 1 && middle !== null
      ? [
          [t("Fastest"), Math.min(...times)],
          [t("Typical"), middle],
          [t("Slowest"), Math.max(...times)],
        ]
      : [];
  return (
    <Popover open={open} anchor={anchor} label={title} onClose={onClose} className="w-[340px] p-4">
      <div className="flex items-start justify-between gap-3">
        <PopoverHead title={title}>{shown && <span className="tabular">{clock(shown.at)}</span>}</PopoverHead>
        {shown && (
          <span className={clsx("shrink-0 text-[1.5rem] leading-7 font-semibold tracking-[-0.01em] tabular", shown.ms === null && "text-[1.0625rem] text-bad")}>
            {shown.ms === null ? t("No answer") : ms(shown.ms)}
          </span>
        )}
      </div>
      <Bars history={past} pointed={pointed} onPoint={setPointed} />
      {range.length > 0 && (
        <dl className="mt-3 grid grid-cols-3 rounded-xl bg-fill py-2.5 text-center">
          {range.map(([term, value]) => (
            <div key={term} className="flex flex-col-reverse">
              <dt className="mt-0.5 text-[0.6875rem] text-fg-2">{term}</dt>
              <dd className="text-[0.875rem] font-medium tabular">{ms(value)}</dd>
            </div>
          ))}
        </dl>
      )}
      <dl className="mt-2 divide-y divide-line">
        {facts.map(([term, detail, copy]) => (
          <div key={term} className="flex min-h-9 items-center gap-2 py-1 text-[0.8125rem]">
            <dt className="shrink-0 text-fg-3">{term}</dt>
            <dd className="ml-auto min-w-0 text-right break-words">{detail}</dd>
            {copy && <CopyButton value={detail} label={copy} />}
          </div>
        ))}
      </dl>
      <div className="mt-3 flex items-center gap-1.5">
        <Button size="sm" onClick={onCheck} disabled={checking}>
          <RotateCw className={clsx("size-3", checking && "animate-spin")} aria-hidden />
          {t("Check again")}
        </Button>
        {onRemove && (
          <Button size="sm" onClick={() => onTest(name)}>
            <Crosshair className="size-3" aria-hidden />
            {t("Test")}
          </Button>
        )}
        {onRemove && (
          <Button size="sm" variant="danger" className="ml-auto" aria-label={t("Remove {host}", { host: name })} onClick={onRemove}>
            {t("Remove")}
          </Button>
        )}
      </div>
    </Popover>
  );
}

/** A bar for each check, newest at the right: its height is the time, and a failed one is full height in red. */
function Bars({ history, pointed, onPoint }: { history: Checked[]; pointed: Checked | null; onPoint(entry: Checked | null): void }) {
  const top = Math.max(1, ...history.map((entry) => entry.ms ?? 0));
  const empty = HISTORY - history.length;
  const point = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const index = Math.floor(((event.clientX - box.left) / box.width) * HISTORY) - empty;
    onPoint(history[Math.min(index, history.length - 1)] ?? null);
  };
  return (
    <div aria-hidden onPointerMove={point} onPointerLeave={() => onPoint(null)} className="mt-3 flex h-12 items-end gap-[3px]">
      {Array.from({ length: HISTORY }, (_, slot) => {
        const entry = history[slot - empty];
        const height = !entry ? "3px" : entry.ms === null ? "100%" : `${Math.max(10, (entry.ms / top) * 100)}%`;
        return (
          <span
            key={slot}
            className={clsx("flex-1 rounded-[3px] transition-[height,opacity] duration-300", !entry ? "bg-bg-3" : entry.ms === null ? "bg-bad" : "bg-accent", entry && pointed && entry !== pointed && "opacity-45")}
            style={{ height }}
          />
        );
      })}
    </div>
  );
}

function AddSite({ sites, onAdd }: { sites: string[]; onAdd(site: string): void }) {
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const [refused, setRefused] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const id = useId();
  const close = () => {
    setOpen(false);
    setTyped("");
    setRefused(false);
  };
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!typed.trim()) return;
    const site = siteName(typed);
    setRefused(site === null);
    if (site === null) return;
    if (!sites.includes(site)) onAdd(site);
    close();
  };
  const examples = EXAMPLE_SITES.filter((site) => !sites.includes(site));
  const plus = <Plus className="size-4" aria-hidden />;
  return (
    <>
      {sites.length ? (
        <IconButton ref={button} label={t("Add a site")} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(!open)}>
          {plus}
        </IconButton>
      ) : (
        <Button ref={button} variant="ghost" aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(!open)}>
          {plus}
          {t("Add a site")}
        </Button>
      )}
      <Popover open={open} anchor={button} label={t("Add a site")} onClose={close} className="w-[340px] p-4">
        <PopoverHead title={t("Add a site")}>{t("Netwend checks whether it answers, and how fast.")}</PopoverHead>
        <form onSubmit={add} className="mt-3 flex items-center gap-2">
          <input
            data-first
            value={typed}
            onChange={(event) => {
              setTyped(event.target.value);
              setRefused(false);
            }}
            placeholder={t("Such as example.com")}
            aria-label={t("Add a site")}
            aria-invalid={refused}
            aria-describedby={refused ? id : undefined}
            spellCheck={false}
            autoCapitalize="off"
            className={clsx(inputClass, "min-w-0 flex-1 px-3")}
          />
          <Button variant="primary" type="submit" disabled={!typed.trim()}>
            {t("Add")}
          </Button>
        </form>
        {refused && (
          <p id={id} role="alert" className="mt-2 text-[0.75rem] text-warn">
            {t("That isn't a site's address. Write it as in example.com.")}
          </p>
        )}
        {examples.length > 0 && (
          <ul aria-label={t("Examples")} className="mt-3 flex flex-wrap gap-1.5">
            {examples.map((site) => (
              <li key={site}>
                <button
                  type="button"
                  aria-label={t("Add {host}", { host: site })}
                  onClick={() => {
                    onAdd(site);
                    close();
                  }}
                  className="flex h-7 items-center gap-1 rounded-full bg-fill pr-3 pl-2 text-[0.75rem] font-medium transition-colors hover:bg-fill-hi"
                >
                  <Plus className="size-3 text-accent" strokeWidth={2.5} aria-hidden />
                  {site}
                </button>
              </li>
            ))}
          </ul>
        )}
      </Popover>
    </>
  );
}
