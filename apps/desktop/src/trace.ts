// What a traced route says, apart from how the Route screen draws it.

import { dateTime, ms, num } from "./format";
import { fromBackend, plural, t } from "./i18n";
import { CANCELED, type Hop, type TraceReport } from "./types";

/** The mean of a hop's answered probes; null when none was answered. */
export function average(hop: Hop): number | null {
  const answered = hop.samplesMs.filter((sample): sample is number => sample !== null);
  return answered.length ? answered.reduce((sum, sample) => sum + sample, 0) / answered.length : null;
}

/**
 * Where delay is added along the way. A hop counts only when the hops after it
 * stay slow too; a router that answers probes slowly but forwards quickly
 * shows a jump that the next hop takes back.
 */
export function delayStarts(hops: Hop[]): Set<number> {
  const marks = new Set<number>();
  const answered = hops.map((hop) => ({ ttl: hop.ttl, avg: average(hop) })).filter((hop) => hop.avg !== null) as {
    ttl: number;
    avg: number;
  }[];
  for (let index = 1; index < answered.length; index++) {
    const before = answered[index - 1].avg;
    const jump = answered[index].avg - before;
    if (jump < 25) continue;
    const later = answered.slice(index + 1);
    if (later.every((hop) => hop.avg > before + jump * 0.6)) marks.add(answered[index].ttl);
  }
  return marks;
}

export type Tone = "ok" | "warn" | "muted";

/** One sentence on how the trace ended. `route` is "Direct" or "Cloudflare WARP". */
export function verdict(report: TraceReport, route: string, delayFound: boolean): { text: string; tone: Tone } {
  const { host } = report;
  const count = report.hops.length;
  if (report.error === CANCELED) {
    return { tone: "muted", text: plural(count, "Canceled after {count} hop.", "Canceled after {count} hops.") };
  }
  if (report.error) return { tone: "warn", text: fromBackend(report.error) };
  if (report.gaveUpAfterSilence !== null) {
    return {
      tone: "muted",
      text:
        route === "Cloudflare WARP"
          ? t(
              "No router answered for {count} hops in a row, so the trace stopped. WARP carries this computer's traffic in a tunnel, which hides the routers inside it; turn WARP off to see the route your provider takes.",
              { count: report.gaveUpAfterSilence },
            )
          : t(
              "No router answered for {count} hops in a row, so the trace stopped. Many networks drop these probes while passing ordinary traffic.",
              { count: report.gaveUpAfterSilence },
            ),
    };
  }
  if (report.reached && route === "Cloudflare WARP" && count <= 2) {
    return {
      tone: "ok",
      text: t(
        "Reached {host} through WARP. The tunnel carries traffic to Cloudflare in one step, so the routers of your provider and Cloudflare's network don't show; turn WARP off to see them.",
        { host },
      ),
    };
  }
  if (report.reached) {
    return delayFound
      ? {
          tone: "warn",
          text: plural(
            count,
            "Reached {host} in {count} hop. Delay rises at the marked hop and stays up after it.",
            "Reached {host} in {count} hops. Delay rises at the marked hop and stays up after it.",
            { host },
          ),
        }
      : {
          tone: "ok",
          text: plural(
            count,
            "Reached {host} in {count} hop with no lasting jump in delay along the way.",
            "Reached {host} in {count} hops with no lasting jump in delay along the way.",
            { host },
          ),
        };
  }
  return {
    tone: "muted",
    text: plural(
      count,
      "Didn't reach {host} within {count} hop. The host may not answer these probes even though it works.",
      "Didn't reach {host} within {count} hops. The host may not answer these probes even though it works.",
      { host },
    ),
  };
}

/** The route Netwend's own measurements take: "Direct", or the name of what carries them. */
export const routeWord = (route: string) => (route === "Direct" ? t("Direct") : route);

/** How this computer's traffic left when the measurement ran. */
export function routeLine(route: string): string {
  return route === "Direct" ? t("Direct connection") : t("Through {route}", { route });
}

/** The trace as plain text, for the clipboard. */
export function traceText(host: string, route: string, hops: Hop[], report: TraceReport | null, at: number): string {
  const marks = delayStarts(hops);
  const lines = [
    report?.address ? t("Route to {host} ({address})", { host, address: report.address }) : t("Route to {host}", { host }),
    `${dateTime(at)} - ${routeLine(route)}`,
    "",
  ];
  for (const hop of hops) {
    const avg = average(hop);
    const samples = hop.samplesMs.map((sample) => (sample === null ? "*" : num(sample, 1)).padStart(7)).join(" ");
    lines.push(
      [
        String(hop.ttl).padStart(2),
        (hop.address ?? t("No answer")).padEnd(39),
        samples,
        avg === null ? "" : ms(avg).padStart(8),
        marks.has(hop.ttl) ? t("Delay starts here") : "",
      ]
        .join("  ")
        .trimEnd(),
    );
  }
  if (report) lines.push("", verdict(report, route, marks.size > 0).text);
  return lines.join("\n");
}
