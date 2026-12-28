import clsx from "clsx";
import { Search, type LucideIcon } from "lucide-react";
import { useEffect, useId, useState, type KeyboardEvent } from "react";
import { t } from "../i18n";
import { Dialog } from "./Dialog";
import { inputClass } from "./ui";

export interface Command {
  /** What it does, in the words of the button that does the same. */
  label: string;
  /** The part of the app it belongs to. */
  group: string;
  icon: LucideIcon;
  run(): void;
}

/** Sent to the window to open the list of commands, as the top bar does. */
export const OPEN_COMMANDS = "netwend:commands";

/** Everything the app can do, by name. The arrows move, Return runs. */
export function Commands({ open, commands, onClose }: { open: boolean; commands: Command[]; onClose(): void }) {
  const [query, setQuery] = useState("");
  const [here, setHere] = useState(0);
  const id = useId();
  useEffect(() => {
    if (open) {
      setQuery("");
      setHere(0);
    }
  }, [open]);

  const words = query.trim().toLocaleLowerCase().split(/\s+/);
  const shown = commands.filter(({ label, group }) => words.every((word) => `${label} ${group}`.toLocaleLowerCase().includes(word)));
  const current = Math.min(here, shown.length - 1);

  useEffect(() => {
    if (open) document.getElementById(`${id}-${current}`)?.scrollIntoView({ block: "nearest" });
  }, [open, id, current]);

  const run = (command: Command | undefined) => {
    if (!command) return;
    onClose();
    command.run();
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (shown.length) setHere((current + (event.key === "ArrowDown" ? 1 : -1) + shown.length) % shown.length);
    } else if (event.key === "Enter") {
      event.preventDefault();
      run(shown[current]);
    }
  };

  return (
    <Dialog wide closeButton open={open} title={t("Commands")} onClose={onClose}>
      <label className="relative mx-5 mt-3 block">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-3" aria-hidden />
        <input
          autoFocus
          role="combobox"
          aria-expanded
          aria-controls={`${id}-list`}
          aria-activedescendant={shown.length ? `${id}-${current}` : undefined}
          aria-label={t("Search commands")}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setHere(0);
          }}
          onKeyDown={onKey}
          placeholder={t("What do you want to do?")}
          spellCheck={false}
          className={clsx(inputClass, "!h-10 w-full rounded-lg pr-3 pl-9")}
        />
      </label>
      <ul id={`${id}-list`} role="listbox" aria-label={t("Commands")} className="thin-scroll mt-2 h-[340px] min-h-0 px-3 pb-3">
        {shown.length === 0 && <li className="px-2.5 py-3 text-[0.8125rem] text-fg-2">{t("Nothing matches.")}</li>}
        {shown.map((command, index) => (
          <li
            key={`${command.group} ${command.label}`}
            id={`${id}-${index}`}
            role="option"
            aria-selected={index === current}
            onPointerMove={() => setHere(index)}
            onClick={() => run(command)}
            className={clsx("flex h-11 items-center gap-3 rounded-lg px-2.5", index === current && "bg-fill")}
          >
            <command.icon className="size-4 text-fg-2" aria-hidden />
            <span className="min-w-0 flex-1 truncate text-[0.8125rem] font-medium">{command.label}</span>
            <span className="text-[0.75rem] text-fg-3">{command.group}</span>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
