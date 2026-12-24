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
  // The title can change meanwhile. Leaving the field untouched must not put
  // the old one back.
  const [before, setBefore] = useState(value);

  const start = () => {
    setBefore(value);
    setDraft(value);
  };

  const finish = (save: boolean) => {
    const next = draft?.trim();
    setDraft(null);
    if (save && next && next !== before) void onSave(next);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter") finish(true);
    else if (event.key === "Escape") finish(false);
  };

  // Both states share identical outer geometry so switching never shifts surrounding controls.
  const box =
    "box-border block h-10 min-w-0 rounded-control border px-2 text-title leading-none font-semibold";

  return (
    <div className={cn("min-w-0", className)}>
      <div className="-mx-2">
        {draft !== null ? (
          <input
            autoFocus
            aria-label="Meeting title"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onFocus={(event) => event.target.select()}
            onKeyDown={onKeyDown}
            // Switching to another app also blurs; keep editing then.
            onBlur={() => document.hasFocus() && finish(true)}
            className={cn(box, "w-full border-focus bg-subtle ring-2 ring-focus/20 outline-none")}
          />
        ) : (
          <h1 className="min-w-0">
            <button
              type="button"
              title="Rename"
              aria-label={`${value}. Rename`}
              onClick={start}
              className={cn(
                box,
                "max-w-full cursor-text truncate border-transparent text-left hover:bg-hover focus-visible:border-focus focus-visible:ring-2 focus-visible:ring-focus/20 focus-visible:outline-none",
              )}
            >
              {value}
            </button>
          </h1>
        )}
      </div>
    </div>
  );
}
