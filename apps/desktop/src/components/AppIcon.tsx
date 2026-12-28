import clsx from "clsx";
import { useEffect, useState } from "react";
import type { Backend } from "../types";

/** The icons read so far, by the app's path; null for an app without one. They are kept while the window is open. */
const known = new Map<string, string | null>();
const asked = new Map<string, Promise<string | null>>();

function read(backend: Backend, path: string): Promise<string | null> {
  let answer = asked.get(path);
  if (!answer) {
    answer = backend.appIcon(path).catch(() => null);
    asked.set(path, answer);
    void answer.then((icon) => known.set(path, icon));
  }
  return answer;
}

/** An app's own icon. Its first letter stands in while the icon is read, and for an app that has none. */
export function AppIcon({ backend, name, path, className }: { backend: Backend; name: string; path: string; /** Its size. */ className: string }) {
  const [icon, setIcon] = useState(known.get(path) ?? null);
  useEffect(() => {
    let gone = false;
    setIcon(known.get(path) ?? null);
    void read(backend, path).then((next) => !gone && setIcon(next));
    return () => {
      gone = true;
    };
  }, [backend, path]);
  return icon ? (
    <img src={icon} alt="" draggable={false} className={clsx("shrink-0 object-contain", className)} />
  ) : (
    <span aria-hidden className={clsx("relative block shrink-0", className)}>
      <span className="absolute inset-[7%] grid place-items-center rounded-[24%] bg-fill-hi text-[0.75rem] font-semibold text-fg-2">{name.charAt(0).toUpperCase()}</span>
    </span>
  );
}
