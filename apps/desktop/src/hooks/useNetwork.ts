import { useCallback } from "react";
import { errorMessage } from "../api";
import { useKept } from "../kept";
import type { Backend, NetworkReport, PublicInfo } from "../types";

/**
 * What this computer's connection is made of, and the address websites see.
 * Read only when asked: The first ping of the router makes macOS ask whether
 * Netwend may use the local network.
 */
export function useNetwork(backend: Backend) {
  const [report, setReport] = useKept<NetworkReport | null>("network.report", null);
  const [publicInfo, setPublicInfo] = useKept<PublicInfo | null>("network.public", null);
  const [loading, setLoading] = useKept("network.loading", false);
  const [failure, setFailure] = useKept<string | null>("network.failure", null);

  const read = useCallback(async () => {
    setLoading(true);
    setFailure(null);
    try {
      const [network, seen] = await Promise.all([backend.networkInfo(), backend.publicInfo()]);
      setReport(network);
      setPublicInfo(seen);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setLoading(false);
    }
  }, [backend, setReport, setPublicInfo, setLoading, setFailure]);

  return { report, publicInfo, loading, failure, read };
}
