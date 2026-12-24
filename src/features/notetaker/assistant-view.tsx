import { ArrowLeft } from "lucide-react";
import type { KeyboardEvent } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { Chat } from "@/features/assistant/chat";
import { closeAssistant, holdQuote } from "@/stores/assistant";

/** The conversation in place of the meeting, for which this window is too narrow at once. */
export function AssistantView() {
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && !event.defaultPrevented) closeAssistant();
  };
  return (
    <section
      aria-label="Assistant"
      onKeyDown={onKeyDown}
      onPointerDownCapture={holdQuote}
      onFocusCapture={holdQuote}
      className="flex min-h-0 flex-1 flex-col animate-fade-in"
    >
      <div className="flex h-topbar shrink-0 items-center gap-1 px-2">
        <IconButton label="Back to the meeting" onClick={closeAssistant} className="size-titlebar [&_svg]:size-4">
          <ArrowLeft />
        </IconButton>
        <h2 className="text-label font-medium">Assistant</h2>
      </div>
      <Chat full={false} />
    </section>
  );
}
