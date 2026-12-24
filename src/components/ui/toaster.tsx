import { Check, Info, TriangleAlert, X } from "lucide-react";
import { Toast as Radix } from "radix-ui";
import { Button } from "@/components/ui/button";
import { useToasts } from "@/stores/toasts";

const INFO_MS = 4000;
const ICONS = {
  info: <Check aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-text" />,
  hint: <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-muted" />,
  error: <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warn-text" />,
};
/** Time to read it and reach the button. */
const BUTTON_MS = 8000;
/** Errors ask the user to act, so they stay long enough to read twice. */
const ERROR_MS = 15000;

export function Toaster() {
  const { toasts, dismiss } = useToasts();
  return (
    <Radix.Provider swipeDirection="right" label="Notification">
      {toasts.map((toast) => (
        <Radix.Root
          key={toast.id}
          type={toast.tone === "error" ? "foreground" : "background"}
          duration={toast.tone === "error" ? ERROR_MS : toast.button || toast.tone === "hint" ? BUTTON_MS : INFO_MS}
          onOpenChange={(open) => !open && dismiss(toast.id)}
          className="flex items-start gap-2.5 rounded-panel bg-raised py-3 pr-2 pl-3.5 shadow-pop animate-rise-in"
        >
          {ICONS[toast.tone]}
          <div className="min-w-0 flex-1">
            <Radix.Title className="text-label font-medium break-words">{toast.message}</Radix.Title>
            {toast.action && (
              <Radix.Description className="mt-0.5 text-label text-muted">
                {toast.action}
              </Radix.Description>
            )}
          </div>
          {toast.button && (
            <Radix.Action asChild altText={toast.button.label}>
              <Button variant="link" onClick={toast.button.run} className="h-6 text-label">
                {toast.button.label}
              </Button>
            </Radix.Action>
          )}
          <Radix.Close asChild>
            <Button variant="ghost" aria-label="Dismiss" className="size-6 px-0">
              <X aria-hidden />
            </Button>
          </Radix.Close>
        </Radix.Root>
      ))}
      {/* Never over Stop Recording, the question field or what is done with a selection. */}
      <Radix.Viewport
        className="fixed right-5 bottom-5 z-60 flex w-sm max-w-dialog-fit flex-col gap-2 outline-none in-[body:has([data-bottom-bar])]:bottom-notice"
      />
    </Radix.Provider>
  );
}
