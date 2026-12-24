import { AlertDialog as Radix } from "radix-ui";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useReturnFocus } from "@/hooks/use-return-focus";
import { toAppError } from "@/services/api";
import type { AppError } from "@/types";

interface ConfirmProps {
  title: string;
  children: ReactNode;
  confirmLabel: string;
  tone?: "danger" | "primary";
  /** The dialog closes when this resolves and shows the error if it rejects. */
  onConfirm: () => Promise<unknown>;
  onClose: () => void;
}

/** Mount to ask; `onClose` runs after cancelling or succeeding. */
export function Confirm(props: ConfirmProps) {
  const { title, children, confirmLabel, tone = "danger", onConfirm, onClose } = props;
  const returnFocus = useReturnFocus(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      await onConfirm();
      onClose();
    } catch (cause) {
      setError(toAppError(cause));
      setBusy(false);
    }
  };

  return (
    <Radix.Root open onOpenChange={(open) => !open && !busy && onClose()}>
      <Radix.Portal>
        <Radix.Overlay className="fixed inset-0 z-50 bg-scrim animate-fade-in" />
        <Radix.Content
          onCloseAutoFocus={returnFocus}
          className="fixed top-1/2 left-1/2 z-50 w-dialog-fit max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-panel bg-raised p-6 shadow-modal animate-dialog-in"
        >
          <Radix.Title className="text-heading font-semibold text-balance break-words">
            {title}
          </Radix.Title>
          <Radix.Description asChild>
            <div className="mt-2 space-y-2 text-muted">{children}</div>
          </Radix.Description>
          {error && <ErrorNote error={error} className="mt-4" />}
          <div className="mt-6 flex justify-end gap-2">
            <Radix.Cancel asChild>
              <Button disabled={busy}>Cancel</Button>
            </Radix.Cancel>
            <Button variant={tone} disabled={busy} onClick={() => void confirm()}>
              {confirmLabel}
            </Button>
          </div>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
