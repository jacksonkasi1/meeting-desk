import { type KeyboardEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { cn } from "@/lib/cn";
import { attempt } from "@/stores/toasts";

interface InlineNameProps {
  label: string;
  value: string;
  onSave: (name: string) => Promise<unknown>;
  onClose: () => void;
  className?: string;
}

/** A name being changed where it stands. Return saves, Escape cancels. */
export function InlineName({ label, value, onSave, onClose, className }: InlineNameProps) {
  const [name, setName] = useState(value);
  const field = useRef<HTMLInputElement>(null);
  const busy = useRef(false);

  const finish = async (save: boolean, byKey: boolean) => {
    if (busy.current) return;
    const next = name.trim();
    const row = field.current?.closest("li");
    if (save && next && next !== value) {
      busy.current = true;
      const saved = await attempt(async () => {
        await onSave(next);
        return true;
      });
      busy.current = false;
      // The name typed stays, to be corrected, unless the person has gone on.
      if (!saved && byKey) return;
    }
    // At once, so that what was renamed is a button again and can take the keyboard back.
    flushSync(onClose);
    if (byKey) row?.querySelector<HTMLElement>("[data-nav-item]")?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // The list around it has keys of its own.
    event.stopPropagation();
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter") void finish(true, true);
    else if (event.key === "Escape") void finish(false, true);
  };

  return (
    <input
      ref={field}
      autoFocus
      aria-label={label}
      value={name}
      spellCheck={false}
      autoComplete="off"
      onChange={(event) => setName(event.target.value)}
      onFocus={(event) => event.target.select()}
      onKeyDown={onKeyDown}
      // Switching to another app also blurs; keep editing then.
      onBlur={() => document.hasFocus() && void finish(true, false)}
      className={cn(
        "relative z-10 -mx-1.5 block w-full rounded-sm bg-raised px-1.5 font-medium ring-1 ring-focus outline-none",
        className,
      )}
    />
  );
}
