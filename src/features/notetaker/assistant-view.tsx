import { ArrowLeft } from "lucide-react";
import type { KeyboardEvent } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { Chat } from "@/features/assistant/chat";
import { holdQuote } from "@/stores/assistant";
import { returnToQuickChat } from "@/stores/quick-chat";

/** The whole conversation in place of the meeting. The chat at the foot of the meeting shows the same one. */
export function AssistantView() {
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && !event.defaultPrevented) returnToQuickChat();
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
        <IconButton label="Back to the meeting" onClick={returnToQuickChat} className="size-titlebar [&_svg]:size-4">
          <ArrowLeft />
        </IconButton>
        <h2 className="text-label font-medium">Assistant</h2>
      </div>
      <Chat full={false} />
    </section>
  );
}
