import { X } from "lucide-react";
import { Dialog as Radix } from "radix-ui";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { useReturnFocus } from "@/hooks/use-return-focus";
import { cn } from "@/lib/cn";

const SCRIM = "fixed inset-0 z-40 bg-scrim animate-fade-in data-[state=closed]:animate-fade-out";

interface DialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  className?: string;
}

export function Dialog(props: DialogProps) {
  const { open, onOpenChange, title, description, children, footer, className } = props;
  const returnFocus = useReturnFocus(open);
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className={SCRIM} />
        <Radix.Content
          onCloseAutoFocus={returnFocus}
          {...(description ? {} : { "aria-describedby": undefined })}
          className={cn(
            // Hung from the top like a macOS sheet, so growing content moves
            // nothing above it.
            "fixed top-dialog-top left-1/2 z-40 flex max-h-dialog-fit-height w-dialog-fit max-w-dialog -translate-x-1/2 flex-col rounded-panel bg-raised shadow-modal animate-dialog-in data-[state=closed]:animate-dialog-out",
            className,
          )}
        >
          <header className="px-6 pt-5 pb-4">
            <Radix.Title className="pr-8 text-heading font-semibold">{title}</Radix.Title>
            {description && (
              <Radix.Description className="mt-1 text-label text-muted">
                {description}
              </Radix.Description>
            )}
          </header>
          <div className="min-h-0 flex-1 overflow-y-auto px-6 pt-1 pb-5">{children}</div>
          {footer && (
            <footer className="flex items-center justify-end gap-2 border-t border-line px-6 py-4">
              {footer}
            </footer>
          )}
          <CloseButton />
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

/** A panel on the right edge, for editing beside the content it changes. */
export function Sheet({ open, onOpenChange, title, description, className, children }: DialogProps) {
  const returnFocus = useReturnFocus(open);
  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className={SCRIM} />
        <Radix.Content
          onCloseAutoFocus={returnFocus}
          {...(description ? {} : { "aria-describedby": undefined })}
          className={cn(
            "fixed inset-y-0 right-0 z-40 flex w-sheet max-w-full flex-col bg-raised shadow-modal animate-sheet-in",
            className,
          )}
        >
          <header className="px-6 pt-6 pb-4">
            <Radix.Title className="pr-8 text-heading font-semibold">{title}</Radix.Title>
            {description && (
              <Radix.Description className="mt-1 text-label text-muted">
                {description}
              </Radix.Description>
            )}
          </header>
          <div className="min-h-0 flex-1 overflow-y-auto px-6 pt-1 pb-6">{children}</div>
          <CloseButton />
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

function CloseButton() {
  return (
    <Radix.Close asChild>
      <Button variant="ghost" aria-label="Close" className="absolute top-4 right-4 size-8 px-0">
        <X />
      </Button>
    </Radix.Close>
  );
}
