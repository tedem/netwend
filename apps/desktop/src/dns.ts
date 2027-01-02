// What the DNS comparison says, apart from how the DNS screen draws it.

import { dateTime, ms } from "./format";
import { fromBackend, t } from "./i18n";
import type { DnsAnswer, DnsPreset, DnsState, EncryptedDnsState, Platform, ResolverReport } from "./types";

/** WARP answers this computer's lookups from 127.0.2.2 and 127.0.2.3. */
const isWarp = (address: string) => address.startsWith("127.0.2.");

/** A resolver's name as shown: its own, or what this computer's resolver is. */
export function resolverLabel(report: ResolverReport): string {
  if (!report.system) return report.name;
  return isWarp(report.address) ? t("WARP's resolver") : t("This computer's resolver");
}

/** One key per row: This computer's resolver can have the same address as a public one. */
export const resolverKey = (report: ResolverReport) => `${report.system ? "system" : "public"}-${report.address}`;

/**
 * Whether this computer's resolver points the first name somewhere none of the
 * public resolvers do. Big services answer from many addresses, so only a
 * complete miss counts.
 */
export function divergent(reports: ResolverReport[]): ResolverReport | null {
  const system = reports.find((report) => report.system);
  const publicAddresses = new Set(reports.filter((report) => !report.system).flatMap((report) => report.answers[0]?.addresses ?? []));
  const own = system?.answers[0]?.addresses ?? [];
  if (!system || own.length === 0 || publicAddresses.size === 0) return null;
  return own.some((address) => publicAddresses.has(address)) ? null : system;
}

/** The median answer time of the public resolver at `address`, when it was measured. */
export function publicMedian(reports: ResolverReport[] | null, address: string): number | null {
  return reports?.find((report) => !report.system && report.address === address)?.medianMs ?? null;
}

export const sameServers = (a: string[], b: string[]) => a.length === b.length && a.every((server, index) => server === b[index]);

/** Whether `servers` are the ones set, apart from IPv6 ones on a connection that has no IPv6. */
export function inUse(servers: string[], state: Pick<DnsState, "servers" | "ipv4Only">): boolean {
  const possible = state.ipv4Only ? servers.filter((server) => !server.includes(":")) : servers;
  return sameServers(possible, state.servers);
}

export type ServerChoice = { kind: "automatic" } | { kind: "preset"; preset: DnsPreset } | { kind: "custom"; text: string };

/** The servers a choice stands for; null while what was typed isn't one to four addresses. */
export function serversOf(choice: ServerChoice): string[] | null {
  if (choice.kind === "automatic") return [];
  if (choice.kind === "preset") return [...choice.preset.servers];
  const list = choice.text
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter(Boolean);
  const valid = list.length > 0 && list.length <= 4 && list.every((part) => /^[0-9a-f:.]+$/i.test(part));
  return valid ? list : null;
}

/**
 * Whether choosing `choice` leaves encryption open, so that the user is asked.
 * On Windows, HTTPS comes with the servers, `servers`. On macOS it takes the
 * profile of the chosen provider, and without it, an installed one has to go.
 * `unreachable` providers don't answer over HTTPS. While `profile` is still
 * being read, the user is asked too, rather than decided for.
 */
export function asksEncryption(
  system: Platform,
  choice: ServerChoice,
  servers: string[],
  state: Pick<DnsState, "encryptable">,
  profile: Pick<EncryptedDnsState, "supported" | "installed"> | null,
  unreachable: (provider: string) => boolean,
): boolean {
  if (system === "windows") return servers.some((server) => state.encryptable?.includes(server.toLowerCase()));
  if (system !== "macos" || choice.kind !== "preset") return false;
  if (!profile) return true;
  if (!profile.supported) return false;
  return profile.installed !== null || !unreachable(choice.preset.id);
}

/** Whether the servers in use are asked over HTTPS because Netwend turned it on, so that it can turn it off again. */
export function canDecrypt(state: Pick<DnsState, "servers" | "encryption" | "encryptable">): boolean {
  return state.encryption === "on" && state.servers.some((server) => state.encryptable?.includes(server.toLowerCase()));
}

/** What a resolver said about one name, in a few words. */
export function answerText(answer: DnsAnswer): string {
  if (answer.error) return fromBackend(answer.error);
  if (answer.rcode === 3) return t("No such name");
  return answer.addresses.length ? answer.addresses.join(", ") : t("No IPv4 address");
}

/** The comparison as plain text, for the clipboard. */
export function dnsText(reports: ResolverReport[], at: number): string {
  const lines = [t("DNS comparison"), dateTime(at), ""];
  for (const report of reports) {
    lines.push(
      report.medianMs === null
        ? t("{resolver} ({address}): no answer", { resolver: resolverLabel(report), address: report.address })
        : t("{resolver} ({address}): median {median}, answered {answered} of {asked}", {
            resolver: resolverLabel(report),
            address: report.address,
            median: ms(report.medianMs, 1),
            answered: report.answered,
            asked: report.answers.length,
          }),
    );
    for (const answer of report.answers) {
      lines.push(`  ${answer.name.padEnd(28)} ${(answer.ms === null ? "—" : ms(answer.ms, 1)).padStart(10)}  ${answerText(answer)}`);
    }
  }
  return lines.join("\n");
}
