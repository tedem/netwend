import type { Choice } from "./connection";
import type { Snapshot } from "./types";

/** Whether connecting would use the built-in WARP client before it has a registration. */
export function needsWarpTerms(snapshot: Snapshot, { method }: Choice): boolean {
  return method === "tunnel" && snapshot.tunnelProvider === "warp" && snapshot.warpBuiltin && !snapshot.warpRegistered;
}
