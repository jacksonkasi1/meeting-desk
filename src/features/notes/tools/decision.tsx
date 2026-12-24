import { Check, X } from "lucide-react";
import { useEffect, useEffectEvent } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { errorText } from "@/lib/error-text";
import type { AppError } from "@/types";

export interface DecisionProps {
  /** Applied already, and can still be taken back. */
  applied: boolean;
  count?: number;
  busy?: boolean;
  error?: AppError | null;
  onApply: () => void;
  onReject: () => void;
  onUndo: () => void;
  /** Puts away what was applied, which also happens by itself. */
  onClose: () => void;
  /** Something else below it is closed already. */
  withoutClose?: boolean;
  className?: string;
}

/** Long enough to look at it once more. */
const SHOWN_MS = 15_000;

/** What to do with a change that is shown in the text. */
export function Decision({ applied, count = 1, busy, error, onApply, onReject, onUndo, onClose, withoutClose, className }: DecisionProps) {
  const close = useEffectEvent(onClose);
  useEffect(() => {
    if (!applied || busy || error) return;
    const timer = setTimeout(close, SHOWN_MS);
    return () => clearTimeout(timer);
  }, [applied, busy, error]);
  return (
    <section aria-label="Suggested change" className={cn("flex items-center gap-0.5", className)}>
      <p role="status" className="flex min-w-0 flex-1 items-center gap-1.5 px-2 text-label text-muted">
        {applied && <Check aria-hidden className="size-4 shrink-0 text-accent-text" />}
        {error ? errorText(error) : applied ? "Applied" : count > 1 ? `${count} suggested changes` : "Suggested change"}
      </p>
      {applied ? (
        <>
          <Button size="sm" variant="ghost" disabled={busy} onClick={onUndo}>
            Undo
          </Button>
          {!withoutClose && (
            <IconButton label="Close" onClick={onClose} className="size-7">
              <X />
            </IconButton>
          )}
        </>
      ) : (
        <>
          <Button size="sm" variant="ghost" disabled={busy} onClick={onReject}>
            Reject
          </Button>
          <Button size="sm" variant="primary" disabled={busy} onClick={onApply}>
            {busy ? "Applying…" : "Apply"}
          </Button>
        </>
      )}
    </section>
  );
}
