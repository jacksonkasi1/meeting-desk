import { type KeyboardEvent, useState } from "react";
import { cn } from "@/lib/cn";

interface EditableTitleProps {
  value: string;
  onSave: (title: string) => Promise<unknown>;
  className?: string;
}

/** A heading that becomes a field when clicked. Enter saves, Escape cancels. */
export function EditableTitle({ value, onSave, className }: EditableTitleProps) {
  const [draft, setDraft] = useState<string | null>(null);

  const finish = (save: boolean) => {
    const next = draft?.trim();
    setDraft(null);
    if (save && next && next !== value) void onSave(next);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter") finish(true);
    else if (event.key === "Escape") finish(false);
  };

  // Both states share a box, so switching does not move the text.
  const box = "-ml-2 h-9 min-w-0 rounded-control px-2 text-title font-semibold";

  if (draft !== null) {
    return (
      <input
        autoFocus
        aria-label="Meeting title"
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onFocus={(event) => event.target.select()}
        onKeyDown={onKeyDown}
        // Switching to another app also blurs; keep editing then.
        onBlur={() => document.hasFocus() && finish(true)}
        className={cn(box, "w-full flex-1 bg-subtle outline-2 outline-focus", className)}
      />
    );
  }
  return (
    <h1 className={cn("min-w-0", className)}>
      <button
        type="button"
        title="Rename"
        aria-label={`${value}. Rename`}
        onClick={() => setDraft(value)}
        className={cn(box, "block max-w-full cursor-text truncate text-left hover:bg-hover")}
      >
        {value}
      </button>
    </h1>
  );
}
