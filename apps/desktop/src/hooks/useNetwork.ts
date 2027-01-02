import { useCallback } from "react";
import { errorMessage } from "../api";
import { keep, useKept } from "../kept";
import type { Backend, NetworkReport, PublicInfo } from "../types";

/** The route that carries what browsers ask for, when it isn't this computer's own connection. */
export type Through = "tor" | "tunnel" | null;

/** Counts the starts and stops, so an answer from before the last one is told apart. */
let changes = 0;

/** Forgets the address seen through a route, as after a start or stop: The same route may go out somewhere else now. */
export function forgetRouted() {
  changes += 1;
  keep("network.routed", null);
  keep("network.asking", false);
}

/**
 * What this computer's connection is made of, and the address websites see:
 * through the route `through`, and of the connection itself.
 * Read only when asked: The first ping of the router makes macOS ask whether
 * Netwend may use the local network.
 */
export function useNetwork(backend: Backend, through: Through) {
  const [report, setReport] = useKept<NetworkReport | null>("network.report", null);
  const [publicInfo, setPublicInfo] = useKept<PublicInfo | null>("network.public", null);
  /** What was seen through a route counts for that route only. */
  const [routed, setRouted] = useKept<{ through: Through; info: PublicInfo } | null>("network.routed", null);
  const [loading, setLoading] = useKept("network.loading", false);
  const [asking, setAsking] = useKept("network.asking", false);
  const [failure, setFailure] = useKept<string | null>("network.failure", null);

  /** Asks through the route alone. */
  const ask = useCallback(async () => {
    const asked = changes;
    setAsking(true);
    const info = await backend.publicInfo(true).catch((error) => ({ ip: null, country: null, colo: null, warp: null, error: errorMessage(error) }));
    if (asked !== changes) return;
    setRouted({ through, info });
    setAsking(false);
  }, [backend, through, setRouted, setAsking]);

  const read = useCallback(async () => {
    setLoading(true);
    setFailure(null);
    try {
      // With Tor on, nothing goes past it by itself: A direct request would
      // show the address that Tor hides.
      const direct = through === "tor" ? null : backend.publicInfo(false);
      if (through === "tunnel") void ask();
      const [network, seen] = await Promise.all([backend.networkInfo(), direct]);
      setReport(network);
      if (seen) setPublicInfo(seen);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setLoading(false);
    }
  }, [backend, through, ask, setReport, setPublicInfo, setLoading, setFailure]);

  return { report, publicInfo, routed: routed?.through === through ? routed.info : null, loading, asking, failure, read, ask };
}
