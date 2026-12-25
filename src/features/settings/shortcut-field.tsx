import { X } from "lucide-react";
import { useId, useRef } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { FIELD } from "@/components/ui/input";
import { Keycaps } from "@/components/ui/keycaps";
import { Row } from "@/components/ui/rows";
import { cn } from "@/lib/cn";
import type { Shortcut, ShortcutInfo } from "@/types";
import { labelKeys, shortcutKeys, shortcutName } from "./shortcut";
import { useShortcutPress } from "./use-shortcut-press";

interface ShortcutFieldProps {
  title: string;
  description?: string;
  value: Shortcut | null;
  /** What Rust says about it. Undefined until it has answered. */
  info: ShortcutInfo | undefined;
  allowLone?: boolean;
  /** Shows the keys that work now, where the chosen ones wait for macOS. The reason is said elsewhere. */
  showWorking?: boolean;
  /** Why this one cannot be had. */
  refuse: (shortcut: Shortcut) => string | null;
  onChange: (shortcut: Shortcut | null) => void;
}

function problemOf(value: Shortcut, info: ShortcutInfo): string | null {
  switch (info.problem) {
    case "needs_accessibility":
      return `${shortcutName(value)} alone works once typing is allowed below.${info.label ? ` Until then, use ${info.label}.` : ""}`;
    case "taken":
      return "Another app uses this. Choose a different one.";
    case "invalid":
      return "This one doesn't work. Choose a different one.";
    case null:
      return null;
  }
}

/** A shortcut, changed by pressing another one. */
export function ShortcutField({ title, description, value, info, allowLone = false, showWorking = false, refuse, onChange }: ShortcutFieldProps) {
  const button = useRef<HTMLButtonElement>(null);
  const { waiting, problem, held, start, stop } = useShortcutPress({ button, allowLone, refuse, onChoose: onChange });
  const note = useId();
  // Until macOS allows the chosen keys, others stand in for them.
  const standIn = showWorking && info?.problem === "needs_accessibility" && info.label ? info.label : null;
  const wrong = value && info && !standIn ? problemOf(value, info) : null;
  const name = value ? (info && !info.problem && info.label) || shortcutName(value) : "None";
  // That macOS has not been asked yet is no fault.
  const amiss = waiting ? problem !== null : wrong !== null && info?.problem !== "needs_accessibility";
  const text = waiting ? (problem ?? (allowLone ? "Press keys, tap ⌥ alone, or press a middle or side mouse button. Esc cancels." : "Press keys together, or a middle or side mouse button. Esc cancels.")) : (wrong ?? (value?.kind === "mouse" ? "The app under the pointer gets the click too." : description));
  return (
    <Row
      title={title}
      description={
        text && (
          <span id={note} role={waiting ? "status" : undefined} className={cn(amiss && "text-warn-text")}>
            {text}
          </span>
        )
      }
    >
      {value && !waiting && (
        <IconButton label={`Remove the shortcut for ${title}`} hint="Remove" onClick={() => onChange(null)}>
          <X />
        </IconButton>
      )}
      <button
        ref={button}
        type="button"
        // A lone key is drawn with its name, and is read as it is drawn.
        aria-label={`${title} shortcut: ${waiting ? "press the keys" : standIn ? standIn : value?.kind === "modifier" ? shortcutKeys(value, name).join(" ") : name}`}
        aria-describedby={text ? note : undefined}
        onClick={waiting ? stop : start}
        className={cn(FIELD, "h-8 w-32 px-1.5 text-label", waiting && "border-accent-solid", (waiting || !value) && "text-muted")}
      >
        {waiting ? (held ? <Keycaps keys={[...held]} /> : "Press keys…") : standIn ? <Keycaps keys={labelKeys(standIn)} /> : value ? <Keycaps keys={shortcutKeys(value, name)} /> : name}
      </button>
    </Row>
  );
}
