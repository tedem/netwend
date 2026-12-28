import clsx from "clsx";
import { AppWindow, Building2, Clapperboard, ExternalLink, Gamepad2, Globe, Laptop, Lightbulb, RotateCw, Router, Video, type LucideIcon } from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
import { useId, useState } from "react";
import type { Screen } from "../components/TopBar";
import { Button, CopyReport, Page, StatusDot } from "../components/ui";
import { activities, finding, median, NOTHING, parts, stretchOf, type Activity, type Finding, type Grade, type Part, type Reach, type Readings, type Stretch } from "../checkup";
import { dateTime, list, ms, num } from "../format";
import { fromBackend, t } from "../i18n";
import { EASE } from "../motion";
import { palette } from "../palette";
import { platform } from "../platform";
import { cancelRun, startCheckup, useRuns, type CheckupRun } from "../runs";
import type { Backend } from "../types";
import { kindName } from "./tests/ThisConnection";

const colors: Record<Grade, string> = { good: palette.on, fair: palette.caution, poor: palette.bad };

/** What a finding says: what it is, what it means, and what to do about it. */
function words(found: Finding, readings: Readings): { title: string; text: string; tip: string } {
  switch (found) {
    case "offline":
      return {
        title: t("This computer isn't on a network"),
        text: t("There is no connection to measure."),
        tip: t("Turn Wi-Fi on or plug in a cable, then check again."),
      };
    case "no-internet":
      return {
        title: t("The internet doesn't answer"),
        text: readings.router ? t("Your router answers, but nothing after it does.") : t("This computer is on a network, but nothing answers from outside it."),
        tip: t("Restart your router. If that doesn't help, call your provider."),
      };
    case "home":
      return readings.kind === "Wi-Fi"
        ? {
            title: t("The trouble is your Wi-Fi"),
            text: t("The way from this computer to your router is slow or uneven."),
            tip: t("Move closer to the router or plug in a cable, then check again."),
          }
        : {
            title: t("The trouble is in your own network"),
            text: t("The way from this computer to your router is slow or uneven."),
            tip: t("Try another cable or port, and restart your router."),
          };
    case "line":
      return {
        title: t("The trouble is your provider's line"),
        text: t("Your own network is fine, but what comes after your router is slow or loses data."),
        tip: t("Restart your router. If it stays this way, tell your provider."),
      };
    case "beyond":
      return {
        title: t("The trouble is beyond your provider"),
        text: t("Your network and your provider's line are fine, but the way on to the internet is slow."),
        tip: t("This often passes by itself, so check again later."),
      };
    case "tunnel":
      return {
        title: t("The trouble is your VPN or WARP"),
        text: t("This computer's traffic goes through a tunnel, and that way is slow."),
        tip: t("Turn the tunnel off, then check again to compare."),
      };
    case "unclear":
      return {
        title: t("Your connection is slow"),
        text: t("Your router didn't answer, so Netwend can't tell your own network from the line."),
        tip: t("Move closer to the router or plug in a cable, then check again."),
      };
    case "dns":
      return {
        title: t("The trouble is your DNS server"),
        text: t("The line is fine, but looking up the names of sites takes too long."),
        tip: t("Compare DNS servers and choose a faster one."),
      };
    case "busy":
      return {
        title: t("Your line slows down when it's busy"),
        text: t("By itself it's quick, but a download or an upload makes everything else wait."),
        tip: t("Pause large downloads during calls and games. If your router has SQM or Smart QoS, turn it on."),
      };
    case "narrow":
      return {
        title: t("Your line is short on speed"),
        text: t("It answers quickly, but downloads reach only {speed} Mbit/s.", { speed: num(readings.load?.download.mbps ?? 0, 1) }),
        tip: t("See whether something else is downloading, then compare it with the speed you pay for."),
      };
    case "site":
      return {
        title: t("Your connection is fine"),
        text: t("But there is no answer from {sites}.", { sites: list(readings.silent) }),
        tip: t("The site itself may be down, or your network may block it."),
      };
    case "fine":
      return {
        title: t("Your connection is fine"),
        text: t("Every part of the way answers quickly."),
        tip: t("If something is still slow, it's probably that site or app."),
      };
  }
}

/** What is looked at in each step. */
function stepWords(step: number): { title: string; text: string } {
  switch (step) {
    case 1:
      return { title: t("Looking at your network"), text: t("from this computer to your router") };
    case 2:
      return { title: t("Looking at your line"), text: t("from your router to your provider") };
    case 3:
      return { title: t("Looking at the internet"), text: t("from your provider on, with DNS and your sites") };
    default:
      return { title: t("Filling your line"), text: t("how it answers during a download and an upload") };
  }
}

/** Finds out why the internet is slow: each part of the way in turn, then one sentence on where the trouble is. */
export function Checkup({ backend, sites, onRouter, onGo }: { backend: Backend; sites: string[]; /** Opens the router's own page. */ onRouter(): void; onGo(screen: Screen): void }) {
  const { active, canceling, checkup } = useRuns();
  const [detailed, setDetailed] = useState(false);
  const running = active === "checkup";
  const readings = checkup?.readings ?? NOTHING;
  const done = checkup !== null && !running && !checkup.canceled && !checkup.failure;
  const found = done ? finding(readings) : null;

  const step = running ? checkup?.step : null;
  const looking = step ? stepWords(step) : null;
  const result = found && words(found, readings);
  const title = looking?.title ?? result?.title ?? (checkup?.canceled ? t("Checkup canceled") : checkup?.failure ? t("The checkup didn't finish") : t("Why is my internet slow?"));
  const text = looking
    ? t("Step {step} of 4: {what}", { step: step ?? 1, what: looking.text })
    : (result?.text ??
      (checkup?.failure ? fromBackend(checkup.failure) : t("Netwend measures each part of the way and says where the trouble is.")));
  const good = done ? activities(readings) : null;

  const start = () => {
    setDetailed(false);
    void startCheckup(backend, sites);
  };
  const router = (
    <Button size="lg" onClick={onRouter}>
      <Router className="size-4" strokeWidth={1.75} aria-hidden />
      {t("Router page")}
      <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
    </Button>
  );

  return (
    <Page title={t("Checkup")}>
      <div className="flex flex-1 flex-col items-center text-center" style={{ paddingTop: "max(20px, calc(50vh - 236px))" }}>
        <Way readings={readings} step={step ?? null} trouble={found && stretchOf(found)} />

        <div role="status" className="mt-12 short:mt-7">
          <h2 className="text-[2.5rem] leading-[1.1] font-semibold tracking-[-0.01em]">{title}</h2>
          <p className="mx-auto mt-2 max-w-[62ch] text-[1.0625rem] leading-6 text-fg-3">{text}</p>
          {result && (
            <p className="mx-auto mt-2.5 flex max-w-[64ch] items-start justify-center gap-2 text-[0.9375rem] font-medium">
              <Lightbulb className="mt-0.5 size-[17px] shrink-0 text-accent" strokeWidth={1.75} aria-hidden />
              {result.tip}
            </p>
          )}
        </div>

        <div className="mt-6 flex flex-wrap justify-center gap-2 short:mt-4">
          {running ? (
            <Button size="lg" busy={canceling} onClick={() => void cancelRun(backend)}>
              {t("Cancel")}
            </Button>
          ) : (
            <>
              <Button size="lg" variant="primary" disabled={active !== null} onClick={start}>
                {checkup && <RotateCw className="size-4" aria-hidden />}
                {checkup ? t("Look again") : t("Start")}
              </Button>
              {found === "dns" && (
                <Button size="lg" onClick={() => onGo("DNS")}>
                  {t("Compare DNS servers")}
                </Button>
              )}
              {done && readings.kind && (
                <Button size="lg" aria-expanded={detailed} onClick={() => setDetailed(!detailed)}>
                  {t("Details")}
                </Button>
              )}
              {router}
            </>
          )}
        </div>
        {!running && active !== null && <p className="mt-3 text-[0.8125rem] text-fg-3">{t("Another measurement is running. The checkup can start when it ends.")}</p>}

        {done && detailed && checkup && <Details run={checkup} />}

        <div className="mt-auto pt-7 short:pt-5">
          {good ? <Activities grades={good} /> : !checkup && <p className="max-w-[72ch] text-[0.8125rem] text-fg-3">{t("It takes about a minute. The last step fills your line for about 20 seconds, which can use a lot of data on a mobile plan.")}</p>}
        </div>
      </div>
    </Page>
  );
}

/** The way to the internet, stop by stop, with a line between them that is as calm as the answers were. */
function Way({ readings, step, trouble }: { readings: Readings; step: number | null; trouble: Stretch | null }) {
  const measured = parts(readings);
  const [home, line, beyond] = measured;
  // A provider that wasn't found isn't drawn, once it was looked for.
  const passed = step === null ? readings.kind !== null : step > 2;
  const provider = readings.provider !== null || !(passed || readings.tunneled);
  const stops: { icon: LucideIcon; name: string; known: boolean }[] = [
    { icon: Laptop, name: t("Your computer"), known: readings.kind !== null || step !== null },
    { icon: Router, name: t("Your router"), known: readings.router !== null },
    ...(provider ? [{ icon: Building2, name: t("Your provider"), known: readings.provider !== null }] : []),
    { icon: Globe, name: t("Internet"), known: readings.internet !== null },
  ];
  const stretches: { part: Part; name: string; busy: boolean }[] = [
    { part: home, name: readings.kind ? kindName(readings.kind) : t("Your network"), busy: step === 1 },
    ...(provider ? [{ part: line, name: t("Line"), busy: step === 2 }] : []),
    { part: beyond, name: provider ? t("Beyond") : t("Line and beyond"), busy: step === 3 || (step === 2 && !provider) },
  ];
  return (
    <ol className="flex w-full max-w-[716px] items-start pb-9">
      {stops.map(({ icon: Icon, name, known }, index) => {
        const next = stretches[index];
        // The one asked now; the last step goes all the way out.
        const asked = step !== null && index === Math.min(step, stops.length - 1);
        const bad = next && (next.part.stretch === trouble || (trouble === "line" && !provider && next.part.stretch === "beyond"));
        return (
          <li key={name} className={clsx("flex items-start", next && "flex-1")}>
            <span className={clsx("relative grid size-14 shrink-0 place-items-center rounded-full bg-rest shadow-[0_0_0_1px_var(--color-line),0_4px_14px_rgb(0_0_0/0.07)] transition-[color,outline-color] duration-300", !known && "text-fg-3", asked ? "outline-2 outline-offset-3 outline-accent" : "outline-2 outline-offset-3 outline-transparent")}>
              <Icon className="size-6" strokeWidth={1.6} aria-hidden />
              <span className="absolute top-full mt-3 text-[0.875rem] leading-5 font-medium whitespace-nowrap">{name}</span>
            </span>
            {next && (
              <span className="relative mx-1.5 h-14 min-w-0 flex-1">
                {next.part.beats.length > 0 ? <Wave beats={next.part.beats} /> : <Dots busy={next.busy} />}
                {(next.part.ms !== null || next.busy) && (
                  <span className={clsx("absolute inset-x-0 top-full mt-3 text-[0.8125rem] leading-5 whitespace-nowrap tabular", bad ? "text-warn" : "text-fg-3")}>
                    {next.name} <b className={clsx("font-semibold", !bad && "text-fg")}>{next.part.ms === null ? "..." : ms(next.part.ms)}</b>
                  </span>
                )}
              </span>
            )}
          </li>
        );
      })}
    </ol>
  );
}

/** A stretch that isn't measured yet. */
function Dots({ busy }: { busy: boolean }) {
  return (
    <span
      aria-hidden
      className={clsx("absolute inset-x-1 top-1/2 h-[3px] -translate-y-1/2", busy && "animate-pulse")}
      style={{ backgroundImage: `radial-gradient(circle, ${busy ? palette.accent : palette.fg3} 1.5px, transparent 1.6px)`, backgroundSize: "11px 3px", opacity: busy ? undefined : 0.5 }}
    />
  );
}

const WIDTH = 200;
const REACH = 34;
const HEIGHT = 2 * REACH + 24;

/** The answers over one stretch: each late one is a rise, in the color of how late it was. */
function Wave({ beats }: { beats: Part["beats"] }) {
  const id = useId();
  const still = useReducedMotion();
  const middle = HEIGHT / 2;
  const step = WIDTH / (beats.length + 1);
  const points = [{ height: 0, grade: beats[0].grade }, ...beats, { height: 0, grade: beats[beats.length - 1].grade }].map(({ height, grade }, index) => ({
    x: index * step,
    y: middle - height * REACH,
    // Between two late answers the line comes down, and is as good as its height.
    color: colors[grade],
  }));
  const path = points.map(({ x, y }, index) => (index === 0 ? `M0 ${y}` : `C${x - step / 2} ${points[index - 1].y} ${x - step / 2} ${y} ${x} ${y}`)).join("");
  return (
    <motion.svg
      aria-hidden
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      preserveAspectRatio="none"
      fill="none"
      className="absolute inset-x-0 top-1/2 w-full -translate-y-1/2 overflow-visible"
      style={{ height: HEIGHT }}
      initial={still ? false : { clipPath: "inset(-20% 100% -20% 0%)" }}
      animate={{ clipPath: "inset(-20% -3% -20% -3%)" }}
      transition={{ duration: 0.7, ease: EASE }}
    >
      <linearGradient id={id} gradientUnits="userSpaceOnUse" x1={0} x2={WIDTH} y1={0} y2={0}>
        {points.map(({ x, color }) => (
          <stop key={x} offset={x / WIDTH} stopColor={color} />
        ))}
      </linearGradient>
      <path d={path} stroke={`url(#${id})`} strokeWidth={5} vectorEffect="non-scaling-stroke" className="line-shadow" />
      <path d={path} stroke={`url(#${id})`} strokeWidth={3} strokeLinecap="round" vectorEffect="non-scaling-stroke" />
    </motion.svg>
  );
}

function Activities({ grades }: { grades: Record<Activity, Grade> }) {
  const each: { key: Activity; icon: LucideIcon; name: string }[] = [
    { key: "calls", icon: Video, name: t("Video calls") },
    { key: "games", icon: Gamepad2, name: t("Games") },
    { key: "films", icon: Clapperboard, name: t("Films") },
    { key: "browsing", icon: AppWindow, name: t("Browsing") },
  ];
  return (
    <dl aria-label={t("What your connection is good enough for")} className="flex flex-wrap justify-center gap-x-12 gap-y-4 text-left">
      {each.map(({ key, icon: Icon, name }) => (
        <div key={key} className="grid grid-cols-[auto_auto] items-center gap-x-[11px]">
          <Icon className="row-span-2 size-5 text-fg-3" strokeWidth={1.6} aria-hidden />
          <dt className="text-[0.8125rem] text-fg-3">{name}</dt>
          <dd className="flex items-center gap-2 text-[0.875rem] font-medium">
            <StatusDot color={colors[grades[key]]} size={7} />
            {gradeWord(grades[key])}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function gradeWord(grade: Grade): string {
  return grade === "good" ? t("Good to go") : grade === "fair" ? t("May stutter") : t("Not enough");
}

/** The numbers behind the result, as terms and values. */
function facts({ router, provider, internet, dns, load }: Readings): [term: string, value: string][] {
  const answers = (reach: Reach | null) => {
    const middle = reach && median(reach.samples);
    return reach && middle !== null ? t("{time}, {received} of {sent} answered", { time: ms(middle, 1), received: reach.samples.length, sent: reach.sent }) : t("No answer");
  };
  const speed = (mbps: number | null | undefined) => (mbps == null ? null : t("{speed} Mbit/s", { speed: num(mbps) }));
  const rows: [string, string | null][] = [
    [t("To your router"), answers(router)],
    [t("To your provider"), provider && answers(provider)],
    [t("To the internet"), answers(internet)],
    [t("Looking up a name"), dns && (dns.ms === null ? t("No answer") : ms(dns.ms, 1))],
    [t("Added when the line is busy"), load?.addedMs == null ? null : ms(load.addedMs)],
    [t("Download"), speed(load?.download.mbps)],
    [t("Upload"), speed(load?.upload.mbps)],
  ];
  return rows.filter((row): row is [string, string] => row[1] !== null);
}

function Details({ run }: { run: CheckupRun }) {
  const { readings } = run;
  const rows = facts(readings);
  const report = () => {
    const { title, text, tip } = words(finding(readings), readings);
    return [t("Checkup"), dateTime(run.at), "", title, text, tip, "", ...rows.map(([term, value]) => `${term}: ${value}`)].join("\n");
  };
  const notes = [
    readings.kept &&
      platform() === "macos" &&
      t("The router didn't answer ping. macOS keeps apps off the local network until allowed: Turn Netwend on in System Settings, Privacy & Security, Local Network. Some routers also ignore ping."),
    readings.tunneled && t("A VPN or WARP carries this computer's traffic, so the part to your provider can't be seen."),
    !readings.tunneled && !readings.provider && readings.internet && t("Your provider's routers didn't answer, so its part is counted with what comes after it."),
    readings.load?.error && fromBackend(readings.load.error),
  ].filter((note): note is string => Boolean(note));
  return (
    <section aria-label={t("Details")} className="mt-7 w-full max-w-[560px] text-left">
      <dl className="card px-5 [&>*+*]:border-t [&>*+*]:border-line">
        {rows.map(([term, value]) => (
          <div key={term} className="flex min-h-10 items-center justify-between gap-6 text-[0.8125rem]">
            <dt className="text-fg-2">{term}</dt>
            <dd className="selectable text-right font-medium tabular">{value}</dd>
          </div>
        ))}
      </dl>
      {notes.map((note) => (
        <p key={note} className="mt-2.5 px-1 text-[0.75rem] leading-relaxed text-fg-3">
          {note}
        </p>
      ))}
      <div className="mt-2 -ml-1">
        <CopyReport text={report} />
      </div>
    </section>
  );
}
