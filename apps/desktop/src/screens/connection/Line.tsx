import clsx from "clsx";
import { Router, type LucideIcon } from "lucide-react";
import { useId, type CSSProperties, type ReactNode } from "react";
import { Tooltip } from "../../components/ui";
import { ms } from "../../format";
import type { Checked } from "../../hooks/useConnectionCheck";
import { t } from "../../i18n";
import { palette } from "../../palette";
import { BEAT_MS, judge, swing, typical, type Beat, type Pulse } from "../../pulse";

/** Where the newest measurement appears, in pixels from the middle: just under the button's edge. */
const START = 58;
/** How far a measurement moves until the next one comes. */
const STEP = 26;
/** The highest rise and the deepest fall. */
const REACH = 40;
/** Room for the stroke and its shadow, over and under. */
const ROOM = 24;
const HEIGHT = 2 * (REACH + ROOM);
const MIDDLE = HEIGHT / 2;
/** From the middle down to what is written under the line. */
const UNDER = REACH + 4;

const colors: Record<Beat, string> = { good: palette.on, slow: palette.caution, bad: palette.bad };

/**
 * Two connections at the middle of the button, across the whole window: this
 * computer's own at the left, Netwend's at the right. Every measurement
 * comes out of nothing beside the button and moves outward. The line rises where an answer took longer than
 * usual, falls where it was faster, and has the color of how good it was.
 * Where nothing was measured, nothing is drawn.
 */
export function Line({ pulse, far, route }: { pulse: Pulse; /** Netwend's way is long on purpose. */ far: boolean; /** What stands at the right, under Netwend's line. */ route: ReactNode }) {
  const own = pulse.own.at(-1);
  return (
    <div className="pointer-events-none absolute top-1/2 left-1/2 w-screen -translate-x-1/2 -translate-y-1/2" style={{ height: HEIGHT }}>
      <div aria-hidden className="line-fade absolute inset-0 overflow-hidden">
        <Wave beats={pulse.own} mirrored />
        <Wave beats={pulse.netwend} far={far} />
      </div>
      {own && (
        <div className={clsx(caption, "right-1/2 mr-[72px]")} style={{ top: MIDDLE + UNDER }}>
          <Tooltip text={t("Your own connection")}>
            <span className="flex h-8 items-center px-3">
              <Reading icon={Router} label={t("Your own connection")} ms={own.ms} />
            </span>
          </Tooltip>
        </div>
      )}
      <div className={clsx(caption, "left-1/2 ml-[72px]")} style={{ top: MIDDLE + UNDER }}>{route}</div>
    </div>
  );
}

const caption = "pointer-events-auto absolute flex w-[min(300px,calc(50vw-72px))] justify-center";

/** A time beside the icon of the way it was measured on. */
export function Reading({ icon: Icon, label, ms: time }: { icon: LucideIcon; label: string; ms: number | null }) {
  return (
    <span className="flex items-center gap-2 text-[0.9375rem] font-medium tabular">
      <Icon className="size-[17px] text-accent" strokeWidth={1.75} aria-hidden />
      <span className="sr-only">{label}</span>
      {time === null ? <span className="text-bad">{t("No answer")}</span> : ms(time)}
    </span>
  );
}

/** One half: the newest measurement beside the button, the oldest farthest out, where the line fades away. */
function Wave({ beats, mirrored = false, far = false }: { beats: Checked[]; mirrored?: boolean; far?: boolean }) {
  const id = useId();
  if (beats.length < 2) return null;
  const usual = typical(beats) ?? 0;
  const points = [...beats].reverse().map((beat, index) => ({
    x: START + index * STEP,
    y: MIDDLE - swing(beat.ms, usual) * REACH,
    beat: judge(beat.ms, usual, far),
  }));
  const end = points[points.length - 1].x;
  // Each keeps its color around itself, and green turns red by way of yellow, not brown.
  const stops = points.flatMap(({ x, beat }, index) => {
    const before = points[index - 1]?.beat;
    const between = before && before !== beat && before !== "slow" && beat !== "slow" ? [{ x: x - STEP / 2, color: colors.slow }] : [];
    return [...between, { x: x - STEP / 4, color: colors[beat] }, { x: x + STEP / 4, color: colors[beat] }];
  });
  const path = points.reduce((drawn, { x, y }, index) => {
    if (index === 0) return `M0 ${y}H${x}`;
    const middle = x - STEP / 2;
    return `${drawn}C${middle} ${points[index - 1].y} ${middle} ${y} ${x} ${y}`;
  }, "");
  const fade = `linear-gradient(90deg, #000 ${end - 3 * STEP}px, transparent ${end}px)`;
  return (
    <div className={clsx("line-start absolute top-0 left-1/2 h-full", mirrored && "origin-left -scale-x-100")}>
      {/* A new key starts the movement again, from where the last one ended. */}
      <svg
        key={beats[beats.length - 1].at}
        width={end}
        height={HEIGHT}
        fill="none"
        className="glide block"
        style={{ "--step": `${-STEP}px`, "--beat": `${BEAT_MS}ms`, maskImage: fade, WebkitMaskImage: fade } as CSSProperties}
      >
        <linearGradient id={id} gradientUnits="userSpaceOnUse" x1={0} x2={end + STEP} y1={0} y2={0}>
          {stops.map((stop) => (
            <stop key={stop.x} offset={stop.x / (end + STEP)} stopColor={stop.color} />
          ))}
        </linearGradient>
        <path d={path} stroke={`url(#${id})`} strokeWidth={5} className="line-shadow" />
        <path d={path} stroke={`url(#${id})`} strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </div>
  );
}
