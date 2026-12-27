import clsx from "clsx";
import { AppWindow, RotateCw } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import type { ReactNode } from "react";
import { Signal } from "../../components/Signal";
import { Button, IconButton, StatusDot } from "../../components/ui";
import { t } from "../../i18n";
import { EASE } from "../../motion";
import { phaseColor, type Status } from "../../status";

/** The panel at the top: whether Netwend is on, in a sentence, and the one thing to do about it. */
export function Header({
  status,
  checking,
  running,
  chosen,
  blocked,
  pending,
  onConnect,
  onStop,
  onOpenApps,
  onCheck,
}: {
  status: Status;
  checking: boolean;
  /** Something is on. */
  running: boolean;
  /** What is on is what is chosen below. */
  chosen: boolean;
  /** What is chosen below can't be connected here. */
  blocked: boolean;
  pending: boolean;
  onConnect(): void;
  onStop(): void;
  /** Opens the running apps again; given while chosen apps are what is on. */
  onOpenApps?: () => void;
  onCheck(): void;
}) {
  let control: ReactNode;
  if (pending) control = <Button busy>{status.title}</Button>;
  else if (!running) {
    control = (
      <Button variant="primary" disabled={blocked} onClick={onConnect}>
        {t("Connect")}
      </Button>
    );
  } else {
    control = (
      <>
        {(!chosen || status.retry) && (
          <Button variant="primary" disabled={blocked} onClick={onConnect}>
            {chosen ? t("Connect again") : t("Switch to this")}
          </Button>
        )}
        <Button onClick={onStop}>{t("Disconnect")}</Button>
      </>
    );
  }

  return (
    <section
      aria-labelledby="connection-title"
      className="theme-dark relative shrink-0 overflow-hidden rounded-xl bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)]"
    >
      <Signal phase={status.phase} scanning={checking} className="absolute inset-y-0 right-0 h-full w-[80%]" />
      {/* Fades the field into the panel so the text stays calm to read. */}
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,var(--color-bg-1)_30%,rgb(13_18_27/0.75)_52%,transparent_80%)]" />
      <div className="relative flex min-h-[180px] flex-col px-5 pt-4 pb-4">
        <div className="flex items-center gap-3" role="status">
          <StatusDot color={phaseColor[status.phase]} pulse={status.phase === "connected"} size={9} />
          <AnimatePresence mode="wait" initial={false}>
            <motion.h1
              key={status.title}
              id="connection-title"
              initial={{ opacity: 0, y: 6, filter: "blur(4px)" }}
              animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
              exit={{ opacity: 0, y: -4, filter: "blur(4px)" }}
              transition={{ duration: 0.22, ease: EASE }}
              className="text-[1.75rem] leading-9 font-medium tracking-[-0.03em]"
            >
              {status.title}
            </motion.h1>
          </AnimatePresence>
        </div>
        {status.route && <p className="mt-1 max-w-[46ch] truncate text-[0.8125rem] text-fg">{status.route}</p>}
        <p className="mt-1 max-w-[46ch] text-[0.8125rem] text-fg-2">{status.detail}</p>
        <div className="mt-auto flex items-center gap-1.5 pt-3">
          {control}
          {onOpenApps && !pending && (
            <Button variant="ghost" onClick={onOpenApps}>
              <AppWindow className="size-3.5" aria-hidden />
              {t("Open apps")}
            </Button>
          )}
          <IconButton label={t("Check again")} onClick={onCheck} disabled={checking || pending}>
            <RotateCw className={clsx("size-3.5", checking && "animate-spin")} aria-hidden />
          </IconButton>
        </div>
      </div>
    </section>
  );
}
