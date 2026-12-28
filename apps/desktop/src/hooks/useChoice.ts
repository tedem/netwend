import { useCallback, useState } from "react";
import { choiceOf, lastChoice, rememberChoice, settle, type Choice } from "../connection";
import { activeProfile } from "../describe";
import type { Snapshot } from "../types";

/**
 * What connects next, and how: one answer for the window and for the icon's
 * menu. It follows what runs whenever that changes. With nothing on, it is
 * the one given last. Null until there is a snapshot to judge it by.
 */
export function useChoice(snapshot: Snapshot | null) {
  const running = snapshot ? activeProfile(snapshot) : undefined;
  const live = snapshot ? choiceOf(snapshot, running) : undefined;
  const [picked, setPicked] = useState<Choice | null>(null);
  const [seen, setSeen] = useState<string | undefined>(undefined);
  if (running?.name !== seen) {
    setSeen(running?.name);
    if (live) setPicked(live);
  }
  const choice = snapshot ? settle(snapshot, picked ?? live ?? lastChoice(snapshot)) : null;

  /** Changes the answer, or the nearest one that works here, and says which it became. */
  const choose = (change: Partial<Choice>): Choice | null => {
    if (!snapshot || !choice) return null;
    const next = settle(snapshot, { ...choice, ...change });
    rememberChoice(next);
    setPicked(next);
    return next;
  };
  const forgetChoice = useCallback(() => setPicked(null), []);
  return { choice, choose, forgetChoice };
}
