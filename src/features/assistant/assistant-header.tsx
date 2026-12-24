import { History, type LucideIcon, Maximize2, Minimize2, SquarePen, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { closeAssistant, collapseAssistant, expandAssistant, useAssistant } from "@/stores/assistant";
import { newConversation } from "@/stores/assistant-talk";

/** What this conversation is, and the few things that can be done with it. */
export function AssistantHeader({ full }: { full: boolean }) {
  const title = useAssistant((s) => s.conversation?.info.title);
  const history = useAssistant((s) => (full ? s.column : s.history));
  const some = useAssistant((s) => !!s.conversations?.length);
  const Title = full ? "h1" : "h2";
  const showHistory = () =>
    useAssistant.setState(full ? { column: !history } : { history: !history });
  const startNew = () => {
    newConversation();
    useAssistant.setState((s) => ({ wantsKeyboard: s.wantsKeyboard + 1 }));
  };
  return (
    <header className="flex h-12 shrink-0 items-center gap-0.5 pr-2 pl-4">
      <Title className="min-w-0 flex-1 truncate text-label font-medium">
        {(history && !full ? "Conversations" : title) ?? "Assistant"}
      </Title>
      {title && <Tool icon={SquarePen} label="New conversation" onClick={startNew} />}
      {some && (
        <Tool
          icon={History}
          label="Conversations"
          pressed={history}
          onClick={showHistory}
        />
      )}
      {full ? (
        <Tool icon={Minimize2} label="Show beside the page" keys="⌘J" onClick={collapseAssistant} />
      ) : (
        <Tool icon={Maximize2} label="Use the full window" onClick={expandAssistant} />
      )}
      <Tool icon={X} label="Close the Assistant" keys={full ? undefined : "⌘J"} onClick={closeAssistant} />
    </header>
  );
}

interface ToolProps {
  icon: LucideIcon;
  label: string;
  keys?: string;
  pressed?: boolean;
  onClick: () => void;
}

function Tool({ icon: Icon, label, keys, pressed, onClick }: ToolProps) {
  return (
    <IconButton
      label={label}
      shortcut={keys}
      aria-pressed={pressed}
      onClick={onClick}
      className="size-titlebar [&_svg]:size-4"
    >
      <Icon />
    </IconButton>
  );
}
