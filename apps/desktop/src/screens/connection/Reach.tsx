import clsx from "clsx";
import { Lightbulb, Plus, X } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { Disclosure, Rows } from "../../components/rows";
import { AnimatedMs, Button, CopyButton, IconButton, Mono, SectionLabel, Sparkline, StatusDot } from "../../components/ui";
import type { Advice } from "../../connection";
import { clock } from "../../format";
import type { History } from "../../hooks/useConnectionCheck";
import { fromBackend, t } from "../../i18n";
import { palette } from "../../palette";
import { MOST_SITES, siteName } from "../../sites";
import type { ConnectionCheck, TargetCheck } from "../../types";

/** Whether the wider internet answers, and each site the user added. */
export function Reach({
  check,
  history,
  checking,
  sites,
  advice,
  onSites,
  onTunnel,
}: {
  check: ConnectionCheck | null;
  history: History;
  checking: boolean;
  sites: string[] | null;
  advice: Advice | null;
  onSites(sites: string[]): void;
  /** Chooses Netwend Tunnel; given when it may help and isn't chosen yet. */
  onTunnel?: () => void;
}) {
  return (
    <section aria-labelledby="reach-label">
      <SectionLabel aside={<Checked at={check?.checkedAt} checking={checking} />}>
        <span id="reach-label">{t("Status")}</span>
      </SectionLabel>
      {advice && (
        <div role="status" className="mb-2 flex items-center gap-2.5 rounded-lg bg-warn/8 px-3 py-2 text-[0.78125rem] text-warn">
          <Lightbulb className="size-4 shrink-0" aria-hidden />
          <span className="min-w-0 flex-1">{advice.text}</span>
          {onTunnel && (
            <Button size="sm" onClick={onTunnel}>
              {t("Choose Netwend Tunnel")}
            </Button>
          )}
        </div>
      )}
      <Rows>
        {["Internet", ...(sites ?? [])].map((name) => (
          <Target
            key={name}
            name={name}
            target={check?.targets.find((target) => target.name === name)}
            check={check}
            history={history[name] ?? []}
            onRemove={name === "Internet" ? undefined : () => onSites((sites ?? []).filter((site) => site !== name))}
          />
        ))}
        {sites && sites.length < MOST_SITES && <AddSite sites={sites} onAdd={(site) => onSites([...sites, site])} />}
      </Rows>
    </section>
  );
}

function Target({
  name,
  target,
  check,
  history,
  onRemove,
}: {
  name: string;
  /** Missing until the first check that asked it is in. */
  target: TargetCheck | undefined;
  check: ConnectionCheck | null;
  history: (number | null)[];
  onRemove?: () => void;
}) {
  const title = name === "Internet" ? t("Internet") : name;
  const color = !target ? palette.fg3 : target.ok ? palette.ok : palette.bad;
  const silent = target?.error ? fromBackend(target.error) : t("No answer");
  const details: [term: string, value: string, copy?: string][] =
    target && check
      ? [
          [t("Host"), target.host, t("Copy host")],
          [t("Sent"), check.path === "proxy" ? t("Through Netwend") : t("Directly")],
          [t("Result"), target.ok ? t("HTTPS answered") : silent],
          [t("Checked"), clock(check.checkedAt)],
        ]
      : [];
  return (
    <div className="group relative">
      <Disclosure
        className="flex pr-11"
        summary={
          <>
            <StatusDot color={color} size={6} />
            <span className="min-w-0 flex-1 truncate text-[0.8125rem]">{title}</span>
            {history.length > 1 && <Sparkline values={history} color={color} />}
            <span className={clsx("max-w-56 truncate text-right font-mono text-[0.75rem] tabular", target && !target.ok ? "text-bad" : "text-fg-2")}>
              {!target ? t("Checking") : target.ok && target.ms !== null ? <AnimatedMs value={target.ms} /> : silent}
            </span>
          </>
        }
      >
        <dl className="py-2 pr-3 pl-[52px]">
          {details.map(([term, detail, copy]) => (
            <div key={term} className="flex h-7 items-center gap-4">
              <dt className="w-24 shrink-0 text-[0.75rem] text-fg-3">{term}</dt>
              <dd className="min-w-0 flex-1 truncate">
                <Mono>{detail}</Mono>
              </dd>
              {copy && <CopyButton value={detail} label={copy} />}
            </div>
          ))}
        </dl>
      </Disclosure>
      {onRemove && (
        <div className="absolute top-2 right-3 opacity-0 group-hover:opacity-100 focus-within:opacity-100">
          <IconButton label={t("Remove {host}", { host: name })} onClick={onRemove} className="size-6">
            <X className="size-3.5" aria-hidden />
          </IconButton>
        </div>
      )}
    </div>
  );
}

function AddSite({ sites, onAdd }: { sites: string[]; onAdd(site: string): void }) {
  const [typed, setTyped] = useState("");
  const [refused, setRefused] = useState(false);
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!typed.trim()) return;
    const site = siteName(typed);
    setRefused(site === null);
    if (site === null) return;
    if (!sites.includes(site)) onAdd(site);
    setTyped("");
  };
  return (
    <div>
      <form onSubmit={add} className="flex h-10 items-center gap-3 px-3">
        <Plus className="size-3.5 shrink-0 text-fg-3" aria-hidden />
        <input
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setRefused(false);
          }}
          placeholder={t("Add a site to check, such as example.com")}
          aria-label={t("Add a site")}
          aria-invalid={refused}
          spellCheck={false}
          autoCapitalize="off"
          className="h-7 min-w-0 flex-1 bg-transparent text-[0.8125rem] text-fg outline-none placeholder:text-fg-3"
        />
        {typed.trim() && (
          <Button size="sm" variant="ghost" type="submit">
            {t("Add")}
          </Button>
        )}
      </form>
      {refused && (
        <p role="alert" className="px-3 pb-2.5 pl-[38px] text-[0.75rem] text-warn">
          {t("That isn't a site's address. Write it as in example.com.")}
        </p>
      )}
    </div>
  );
}

/** "12s ago", kept current. */
function Checked({ at, checking }: { at?: number; checking: boolean }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 5000);
    return () => window.clearInterval(timer);
  }, []);
  if (checking) return <span className="text-[0.6875rem] text-accent">{t("Checking")}</span>;
  if (!at) return null;
  const seconds = Math.max(0, Math.round((now - at) / 1000));
  return (
    <span className="font-mono text-[0.6875rem] text-fg-3 tabular">
      {seconds < 5 ? t("just now") : seconds < 60 ? t("{count}s ago", { count: seconds }) : t("{count}m ago", { count: Math.round(seconds / 60) })}
    </span>
  );
}
