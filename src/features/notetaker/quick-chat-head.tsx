import { ChevronDown, Expand, SquarePen } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { useAssistant } from "@/stores/assistant";
import { newConversation } from "@/stores/assistant-talk";
import { expandQuickChat, useQuickChat } from "@/stores/quick-chat";

// As `PanelTool`, whose file is not loaded by this window.
const LOOK = "size-titlebar [&_svg]:size-4";

/** The few things that can be done with the chat, at the right of its upper edge. */
export function QuickChatHead({ onHide }: { onHide: () => void }) {
  const begun = useAssistant((s) => !!s.conversation);
  const startNew = () => {
    newConversation();
    useQuickChat.setState((s) => ({ wantsKeyboard: s.wantsKeyboard + 1 }));
  };
  return (
    <div className="flex shrink-0 items-center justify-end gap-0.5 px-1.5 pt-2">
      {begun && (
        <IconButton label="New conversation" onClick={startNew} className={LOOK}>
          <SquarePen />
        </IconButton>
      )}
      <IconButton label="Open the full chat" onClick={expandQuickChat} className={LOOK}>
        <Expand />
      </IconButton>
      <IconButton label="Hide the chat" shortcut="Esc" onClick={onHide} className={LOOK}>
        <ChevronDown />
      </IconButton>
    </div>
  );
}
