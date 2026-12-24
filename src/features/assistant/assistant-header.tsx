import { History, Maximize2, Minimize2, SquarePen, X } from "lucide-react";
import { PanelHeader, PanelTool } from "@/components/panel-header";
import { closeAssistant, collapseAssistant, expandAssistant, useAssistant } from "@/stores/assistant";
import { newConversation } from "@/stores/assistant-talk";

/** What this conversation is, and the few things that can be done with it. */
export function AssistantHeader({ full }: { full: boolean }) {
  const title = useAssistant((s) => s.conversation?.info.title);
  const history = useAssistant((s) => (full ? s.column : s.history));
  const some = useAssistant((s) => !!s.conversations?.length);
  const showHistory = () =>
    useAssistant.setState(full ? { column: !history } : { history: !history });
  const startNew = () => {
    newConversation();
    useAssistant.setState((s) => ({ wantsKeyboard: s.wantsKeyboard + 1 }));
  };
  return (
    <PanelHeader as={full ? "h1" : "h2"} title={(history && !full ? "Conversations" : title) ?? "Assistant"}>
      {title && <PanelTool icon={SquarePen} label="New conversation" onClick={startNew} />}
      {some && <PanelTool icon={History} label="Conversations" pressed={history} onClick={showHistory} />}
      {full ? (
        <PanelTool icon={Minimize2} label="Show beside the page" keys="⌘J" onClick={collapseAssistant} />
      ) : (
        <PanelTool icon={Maximize2} label="Use the full window" onClick={expandAssistant} />
      )}
      <PanelTool icon={X} label="Close the Assistant" keys={full ? undefined : "⌘J"} onClick={closeAssistant} />
    </PanelHeader>
  );
}
