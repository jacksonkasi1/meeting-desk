import { type KeyboardEvent } from "react";
import { ResizeHandle } from "@/components/ui/resize-handle";
import { useResizable } from "@/hooks/use-resizable";
import { cn } from "@/lib/cn";
import { closeAssistant, holdQuote, useAssistant } from "@/stores/assistant";
import { useNav } from "@/stores/nav";
import { AssistantHeader } from "./assistant-header";
import { Chat } from "./chat";
import { ConversationList } from "./conversation-list";
import { PANEL, usePanelMax } from "./use-panel-space";

/**
 * The Assistant beside a page or on the whole of it. It is one element in both
 * places, so nothing in it starts again when it moves.
 */
export function Assistant() {
  const open = useAssistant((s) => s.open);
  const full = useNav((s) => s.route.name === "assistant");
  return (open || full) && <AssistantPane full={full} />;
}

function AssistantPane({ full }: { full: boolean }) {
  const max = usePanelMax();
  const { width, handle } = useResizable({ key: "assistant-width", ...PANEL, max, side: "left" });
  const history = useAssistant((s) => s.history);
  const column = useAssistant((s) => s.column && !!s.conversations?.length);

  const onKeyDown = (event: KeyboardEvent) => {
    // Something inside, such as a menu or a name being changed, uses the key first.
    if (event.key !== "Escape" || event.defaultPrevented || full) return;
    const field = event.target as HTMLElement;
    if (field instanceof HTMLTextAreaElement && field.value) return;
    closeAssistant();
  };

  return (
    <section
      role={full ? "main" : "complementary"}
      aria-label="Assistant"
      onKeyDown={onKeyDown}
      onPointerDownCapture={holdQuote}
      onFocusCapture={holdQuote}
      style={full ? undefined : { width }}
      className={cn(
        "relative flex min-w-0 rounded-panel border border-line bg-canvas",
        full ? "flex-1" : "ml-2 shrink-0 animate-sheet-in",
      )}
    >
      {!full && <ResizeHandle label="Width of the Assistant" {...handle} />}
      {full && column && <SideConversations />}
      <div className="flex min-w-0 flex-1 flex-col overflow-clip rounded-panel">
        <AssistantHeader full={full} />
        {!full && history ? <ConversationList className="min-h-0 flex-1" /> : <Chat full={full} />}
      </div>
    </section>
  );
}

/** The earlier conversations beside the one that is open. */
function SideConversations() {
  const { width, handle } = useResizable({ key: "conversations-width", ...CONVERSATIONS, side: "right" });
  return (
    <div style={{ width }} className="relative flex shrink-0 border-r border-line">
      <ConversationList className="min-w-0 flex-1" />
      <ResizeHandle label="Width of the conversations" {...handle} />
    </div>
  );
}

/** At most this wide, the conversation keeps its room in the smallest window. */
const CONVERSATIONS = { initial: 240, min: 200, max: 360 };
