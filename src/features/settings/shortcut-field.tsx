import { X } from "lucide-react";
import { useId } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { FIELD } from "@/components/ui/input";
import { Row } from "@/components/ui/rows";
import { cn } from "@/lib/cn";
import type { Shortcut, ShortcutInfo } from "@/types";
import { shortcutName } from "./shortcut";
import { useShortcutPress } from "./use-shortcut-press";

interface ShortcutFieldProps {
  title: string;
  description?: string;
  value: Shortcut | null;
  /** What Rust says about it. Undefined until it has answered. */
  info: ShortcutInfo | undefined;
  allowLone?: boolean;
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
export function ShortcutField({ title, description, value, info, allowLone = false, onChange }: ShortcutFieldProps) {
  const { waiting, problem, start, stop, handlers } = useShortcutPress({ allowLone, onChoose: onChange });
  const note = useId();
  const wrong = value && info ? problemOf(value, info) : null;
  const name = value ? (info && !info.problem && info.label) || shortcutName(value) : "None";
  // That macOS has not been asked yet is no fault.
  const amiss = waiting ? problem !== null : wrong !== null && info?.problem !== "needs_accessibility";
  const text = waiting ? (problem ?? "Press the keys. Esc cancels.") : (wrong ?? description);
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
        type="button"
        aria-label={`${title} shortcut: ${waiting ? "press the keys" : name}`}
        aria-describedby={text ? note : undefined}
        onClick={waiting ? stop : start}
        {...handlers}
        className={cn(FIELD, "h-8 w-32 px-2.5 text-label", (waiting || !value) && "text-muted")}
      >
        {waiting ? "Press keys…" : name}
      </button>
    </Row>
  );
}
