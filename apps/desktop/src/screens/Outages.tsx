import clsx from "clsx";
import { Building2, Cable, CalendarCheck, CircleHelp, Timer, Wifi, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { errorMessage } from "../api";
import { Button, CopyReport, StatusDot } from "../components/ui";
import { clock, dateTime, ms, num, shortClock } from "../format";
import { fromBackend, language, plural, t } from "../i18n";
import { DAYS, daysOf, HOUR, length, summarizeLog, type Day, type DayPart, type Stretch, type Summary } from "../outages";
import { palette } from "../palette";
import type { Backend, Outage, OutageCause, OutageLog } from "../types";

/** Often enough that a new look shows soon after it happened. */
const READ_EVERY = 3000;

const colors: Record<OutageCause, string> = { line: palette.bad, wifi: palette.caution, network: palette.caution, unknown: palette.fg2 };
const icons: Record<OutageCause, LucideIcon> = { line: Building2, wifi: Wifi, network: Cable, unknown: CircleHelp };

function causeName(cause: OutageCause): string {
  switch (cause) {
    case "line":
      return t("Your provider's line");
    case "wifi":
      return t("Your Wi-Fi");
    case "network":
      return t("Your network");
    case "unknown":
      return t("Cause unknown");
  }
}

/** How Netwend knows. */
function causeWhy(cause: OutageCause): string {
  switch (cause) {
    case "line":
      return t("Your router answered, but nothing after it did.");
    case "wifi":
      return t("Your router didn't answer over Wi-Fi.");
    case "network":
      return t("Your router didn't answer over the cable.");
    case "unknown":
      return t("Your router doesn't tell, or a VPN or WARP was on.");
  }
}

/** A length of time in whole minutes. */
function duration(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  if (minutes < 1) return t("under a minute");
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return plural(minutes, "{count} minute", "{count} minutes");
  const whole = plural(hours, "{count} hour", "{count} hours");
  return rest === 0 ? whole : `${whole} ${plural(rest, "{count} minute", "{count} minutes")}`;
}

/** The same, where there is little room. */
function brief(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  if (minutes < 1) return t("< 1 min");
  const hours = Math.floor(minutes / 60);
  const rest = t("{count} min", { count: num(minutes % 60) });
  return hours === 0 ? rest : minutes % 60 === 0 ? t("{count} h", { count: num(hours) }) : `${t("{count} h", { count: num(hours) })} ${rest}`;
}

const date = (at: number, options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(language(), options).format(at);
const times = (outage: Stretch) => `${shortClock(outage.from)}-${shortClock(outage.to)}`;

function mainly({ cause, all, always }: NonNullable<Summary["main"]>, count: number): string {
  const where = cause === "line" ? t("on your provider's line") : cause === "wifi" ? t("on your Wi-Fi") : t("in your own network");
  if (count === 1) return t("It was {where}.", { where });
  if (always) return all ? t("All were {where}, always {when}.", { where, when: dayPart(always) }) : t("Most were {where}, always {when}.", { where, when: dayPart(always) });
  return all ? t("All were {where}.", { where }) : t("Most were {where}.", { where });
}

function dayPart(part: DayPart): string {
  return part === "night" ? t("at night") : part === "morning" ? t("in the morning") : part === "afternoon" ? t("in the afternoon") : t("in the evening");
}

function words(log: OutageLog, summary: Summary): { title: string; text: string } {
  const { outages, main } = summary;
  const last = log.outages.at(-1);
  if (log.ongoing && last) {
    return { title: t("There is no internet right now"), text: t("Since {time}, for {length}.", { time: shortClock(last.from), length: duration(length(last)) }) };
  }
  if (outages.length === 0) {
    return summary.watched < HOUR
      ? { title: t("Netwend is watching"), text: t("No outage so far. The days fill up while Netwend runs, with its window closed too.") }
      : { title: t("No outages in the last seven days"), text: t("The internet answered whenever Netwend looked.") };
  }
  return {
    title: plural(outages.length, "{count} outage in the last seven days", "{count} outages in the last seven days"),
    text: [t("In all, {length}.", { length: duration(summary.down) }), main && mainly(main, outages.length)].filter(Boolean).join(" "),
  };
}

/** Everything the log holds as plain text, such as for the provider. */
function logText(log: OutageLog): string {
  return [
    t("Outages"),
    dateTime(Date.now()),
    "",
    ...log.outages.map((outage) => `${date(outage.from, { dateStyle: "long" })}, ${times(outage)}: ${causeName(outage.cause)}, ${duration(length(outage))}`),
    "",
    t("Watched for {length} in the last 30 days.", { length: duration(log.watched.reduce((sum, span) => sum + length(span), 0)) }),
  ].join("\n");
}

/** When the internet was gone in the last days, for how long, and where the trouble was. */
export function Outages({ backend, logging, onLog }: { backend: Backend; logging: boolean; onLog(): void }) {
  const [read, setRead] = useState<{ log: OutageLog; at: number } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    let gone = false;
    const load = () =>
      void backend.outageLog().then(
        (log) => {
          if (gone) return;
          setRead({ log, at: Date.now() });
          setFailure(null);
        },
        (error) => !gone && setFailure(errorMessage(error)),
      );
    load();
    const timer = window.setInterval(() => !document.hidden && load(), READ_EVERY);
    document.addEventListener("visibilitychange", load);
    return () => {
      gone = true;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", load);
    };
  }, [backend, logging]);

  if (failure) {
    return (
      <p role="alert" className="selectable text-center text-[0.875rem] text-bad">
        {fromBackend(failure)}
      </p>
    );
  }
  if (!read) return null;
  if (!logging && read.log.watched.length === 0) return <Invitation onLog={onLog} />;
  return <Week {...read} logging={logging} onLog={onLog} />;
}

/** What the log is, before there is one. */
function Invitation({ onLog }: { onLog(): void }) {
  return (
    <section className="flex flex-1 flex-col items-center justify-center pb-16 text-center">
      <h2 className="text-[2.5rem] leading-[1.1] font-semibold tracking-[-0.01em]">{t("When was the internet gone?")}</h2>
      <p className="mt-3 max-w-[56ch] text-[1.0625rem] leading-6 text-fg-3">
        {t("Netwend can keep a log of outages: when each one began, how long it lasted, and whether the trouble was your Wi-Fi or your provider.")}
      </p>
      <Button variant="primary" size="lg" className="mt-6" onClick={onLog}>
        {t("Start the log")}
      </Button>
      <p className="mt-6 max-w-[66ch] text-[0.8125rem] leading-5 text-fg-3">
        {t("While it runs, Netwend asks 1.1.1.1 or 8.8.8.8 for an answer every 15 seconds. The log stays on this computer for 30 days. You can turn it off in Settings.")}
      </p>
    </section>
  );
}

function Week({ log, at, logging, onLog }: { log: OutageLog; at: number; logging: boolean; onLog(): void }) {
  const days = useMemo(() => daysOf(log, at), [log, at]);
  const summary = useMemo(() => summarizeLog(log, at), [log, at]);
  const { title, text } = words(log, summary);
  const last = log.outages.at(-1);
  return (
    <section className="flex flex-1 flex-col items-center">
      <div role="status" className="text-center">
        <h2 className="text-[2.5rem] leading-[1.1] font-semibold tracking-[-0.01em]">{title}</h2>
        <p className="mt-2 text-[1.0625rem] leading-6 text-fg-3">{text}</p>
        {logging && <LastLook look={log.look} />}
        {!logging && (
          <p className="mt-2 flex items-center justify-center gap-2.5 text-[0.875rem]">
            {t("The log is off, so nothing new is added.")}
            <Button size="sm" onClick={onLog}>
              {t("Turn on")}
            </Button>
          </p>
        )}
      </div>

      <Days days={days} ongoing={log.ongoing ? last : undefined} />

      <div className="mt-auto flex flex-wrap items-center justify-center gap-x-11 gap-y-4 pt-8 short:pt-5">
        <dl className="flex flex-wrap justify-center gap-x-11 gap-y-4">
          {summary.causes.map(({ cause, count, down }) => (
            <Fact key={cause} icon={icons[cause]} term={causeName(cause)} value={`${plural(count, "{count} outage", "{count} outages")}, ${brief(down)}`} />
          ))}
          {summary.outages.length > 1 && <Fact icon={Timer} term={t("Longest")} value={duration(summary.longest)} />}
          {summary.outages.length === 0 && <Fact icon={Timer} term={t("Time watched")} value={brief(summary.watched)} />}
          {summary.outages.length === 0 && last && <Fact icon={CalendarCheck} term={t("Last outage")} value={`${date(last.from, { day: "numeric", month: "long" })}, ${brief(length(last))}`} />}
        </dl>
        {log.outages.length > 0 && <CopyReport size="lg" variant="secondary" label={t("Copy the log")} text={() => logText(log)} />}
      </div>
    </section>
  );
}

/** That Netwend is at work: when it last looked, and what it saw. */
function LastLook({ look }: { look: OutageLog["look"] }) {
  const color = look?.found === "answer" ? palette.on : look?.found === "silence" ? palette.bad : palette.fg3;
  return (
    <p aria-live="off" className="mt-2 flex items-center justify-center gap-2 text-[0.8125rem] text-fg-3 tabular">
      <StatusDot color={color} size={7} />
      {look === null
        ? t("Looking for the first time...")
        : look.found === "answer"
          ? t("Last look at {time}: answered in {length}", { time: clock(look.at), length: ms(look.ms ?? 0) })
          : look.found === "silence"
            ? t("Last look at {time}: no answer", { time: clock(look.at) })
            : look.found === "hidden"
              ? t("Tor is on, so Netwend isn't looking")
              : t("Last look at {time}: not online, so nothing is recorded", { time: clock(look.at) })}
    </p>
  );
}

function Fact({ icon: Icon, term, value }: { icon: LucideIcon; term: string; value: string }) {
  return (
    <div className="grid grid-cols-[auto_auto] items-center gap-x-[11px]">
      <Icon className="row-span-2 size-5 text-fg-3" strokeWidth={1.6} aria-hidden />
      <dt className="text-[0.8125rem] text-fg-3">{term}</dt>
      <dd className="text-[0.875rem] font-medium tabular">{value}</dd>
    </div>
  );
}

/** Room left between an outage and the line it breaks, in pixels. */
const BREAK = 8;
const ROW = 25;

/** One line a day, from midnight to midnight, that breaks where the internet did. */
function Days({ days, ongoing }: { days: Day[]; ongoing?: Outage }) {
  const [picked, setPicked] = useState<{ day: number; from: number } | null>(null);
  const close = useCallback(() => setPicked(null), []);
  // Looked up each time: One that goes on gets longer, and a deleted one is gone.
  const row = days.findIndex((day) => day.from === picked?.day);
  const outage = days[row]?.outages.find((one) => one.from === picked?.from);
  const open = outage !== undefined;

  useEffect(() => {
    if (!open) return;
    const press = (event: PointerEvent) => !(event.target as Element).closest?.("[data-outage]") && close();
    const key = (event: KeyboardEvent) => event.key === "Escape" && close();
    window.addEventListener("pointerdown", press);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("pointerdown", press);
      window.removeEventListener("keydown", key);
    };
  }, [open, close]);

  const causes = new Set(days.flatMap((day) => day.outages.map((outage) => outage.cause)));
  return (
    <div className="mt-9 w-full max-w-[700px] short:mt-5">
      <div className="grid grid-cols-[64px_1fr_64px] gap-x-5">
        <div />
        <div className="relative" style={{ height: ROW * DAYS }}>
          {[0, 25, 50, 75, 100].map((left) => (
            <span key={left} aria-hidden className="absolute -inset-y-1 w-px bg-line" style={{ left: `${left}%` }} />
          ))}
          {days.map((day, row) => {
            const today = row === days.length - 1;
            const share = (at: number) => ((at - day.from) / (day.to - day.from)) * 100;
            return (
              <div key={day.from} className="absolute inset-x-0" style={{ top: row * ROW, height: ROW }}>
                <span className={clsx("absolute right-full mr-5 text-[0.8125rem] leading-[25px] font-medium whitespace-nowrap", today ? "text-accent" : "text-fg-2")}>
                  {today ? t("Today") : date(day.from, { weekday: "short", day: "numeric" })}
                </span>
                {day.unseen.map((span) => (
                  <span
                    key={span.from}
                    aria-hidden
                    className="absolute top-1/2 h-[3px] -translate-y-1/2 opacity-55"
                    style={{ left: `calc(${share(span.from)}% + 5px)`, right: `calc(${100 - share(span.to)}% + 5px)`, backgroundImage: `radial-gradient(circle, ${palette.fg3} 1.2px, transparent 1.3px)`, backgroundSize: "9px 3px" }}
                  />
                ))}
                {day.up.map((span) => {
                  const broken = (at: number, side: "from" | "to") => day.outages.some((outage) => outage[side] === at);
                  return (
                    <span
                      key={span.from}
                      aria-hidden
                      className="absolute top-1/2 h-[3px] min-w-[7px] -translate-y-1/2 rounded-full bg-on"
                      style={{ left: `calc(${share(span.from)}% + ${broken(span.from, "to") ? BREAK : 1}px)`, right: `calc(${100 - share(span.to)}% + ${broken(span.to, "from") ? BREAK : 1}px)` }}
                    />
                  );
                })}
                {day.outages.map((outage) => {
                  const on = picked?.day === day.from && picked.from === outage.from;
                  return (
                    <button
                      key={outage.from}
                      type="button"
                      data-outage
                      aria-expanded={on}
                      aria-label={`${date(outage.from, { dateStyle: "long" })}, ${times(outage)}, ${duration(length(outage))}, ${causeName(outage.cause)}`}
                      onClick={() => setPicked(on ? null : { day: day.from, from: outage.from })}
                      className={clsx("absolute top-1/2 h-6 -translate-x-1/2 -translate-y-1/2 rounded-full transition-shadow", on && "bg-rest shadow-[0_0_0_2px_var(--color-accent)]")}
                      style={{ left: `${share((outage.from + outage.to) / 2)}%`, width: `calc(${Math.max(0, share(outage.to) - share(outage.from))}% + 24px)` }}
                    >
                      {/* As wide as the outage, and never too thin to see. */}
                      <span className="absolute inset-x-[8.5px] top-1 h-4 rounded-full forced-color-adjust-none" style={{ background: colors[outage.cause] }} />
                    </button>
                  );
                })}
                {day.down > 0 && <span className="absolute left-full ml-5 text-[0.8125rem] leading-[25px] font-semibold whitespace-nowrap tabular">{brief(day.down)}</span>}
              </div>
            );
          })}
          {outage && <Note row={row} outage={outage} day={days[row]} ongoing={ongoing !== undefined && outage.to === ongoing.to} />}
        </div>
        <div />
        <div />
        <div aria-hidden className="relative mt-2.5 h-5 text-[0.75rem] text-fg-3 tabular">
          {[0, 6, 12, 18, 24].map((hour) => (
            <span key={hour} className="absolute -translate-x-1/2" style={{ left: `${(hour / 24) * 100}%` }}>
              {hour === 24 ? "24:00" : `${String(hour).padStart(2, "0")}:00`}
            </span>
          ))}
        </div>
      </div>
      <ul aria-label={t("Colors")} className="mt-3 flex flex-wrap justify-center gap-x-[22px] gap-y-1 text-[0.78125rem] text-fg-3">
        {(["line", "wifi", "network", "unknown"] as const)
          .filter((cause) => causes.has(cause))
          .map((cause) => (
            <li key={cause} className="flex items-center gap-2">
              <span aria-hidden className="h-[13px] w-1.5 rounded-full forced-color-adjust-none" style={{ background: colors[cause] }} />
              {causeName(cause)}
            </li>
          ))}
        <li className="flex items-center gap-2">
          <span aria-hidden className="h-[3px] w-4 rounded-full bg-on forced-color-adjust-none" />
          {t("Internet was there")}
        </li>
        <li className="flex items-center gap-2">
          <span aria-hidden className="h-[3px] w-5 opacity-70" style={{ backgroundImage: `radial-gradient(circle, ${palette.fg3} 1.2px, transparent 1.3px)`, backgroundSize: "7px 3px" }} />
          {t("Not watched: off, asleep, or no network")}
        </li>
      </ul>
    </div>
  );
}

/** What is known of one outage, beside its mark. */
function Note({ row, outage, day, ongoing }: { row: number; outage: Outage; day: Day; ongoing: boolean }) {
  const share = ((outage.from + outage.to) / 2 - day.from) / (day.to - day.from);
  const below = row < DAYS / 2;
  return (
    <div
      data-outage
      role="status"
      className="glass absolute z-10 w-[280px] rounded-2xl px-[18px] pt-3.5 pb-4 text-left"
      style={{ left: `clamp(0px, calc(${share * 100}% - 140px), calc(100% - 280px))`, ...(below ? { top: (row + 1) * ROW + 8 } : { bottom: (DAYS - row) * ROW + 8 }) }}
    >
      <p className="text-[0.8125rem] text-fg-3">{date(outage.from, { weekday: "long", day: "numeric", month: "long" })}</p>
      <p className="text-[1.375rem] leading-tight font-semibold tabular">{ongoing ? t("Since {time}", { time: shortClock(outage.from) }) : times(outage)}</p>
      <p className="mt-2 flex items-center gap-2 text-[0.8125rem] font-medium">
        <StatusDot color={colors[outage.cause]} size={7} />
        {causeName(outage.cause)}, {duration(length(outage))}
      </p>
      <p className="mt-0.5 text-[0.8125rem] text-fg-3">{causeWhy(outage.cause)}</p>
    </div>
  );
}
