import type { ReactNode } from "react";
import { useAssistant } from "@/stores/assistant";
import { AssistantView } from "./assistant-view";
import { QuickChat } from "./quick-chat";

interface FrameProps {
  header: ReactNode;
  children: ReactNode;
  /** There is no meeting to ask about yet. */
  silent?: boolean;
}

/** The page inside the window, with the chat at its foot, or the whole conversation in its place. */
export function Frame({ header, children, silent = false }: FrameProps) {
  const asking = useAssistant((s) => s.open) && !silent;
  return (
    <div className="flex h-full flex-col overflow-clip bg-sidebar">
      {header}
      <main className="mx-2 mb-2 flex min-h-0 flex-1 flex-col overflow-clip rounded-panel border border-line bg-canvas">
        {asking && <AssistantView />}
        {/* The meeting stays as it is, with its open tab, behind the whole conversation. */}
        <div className={asking ? "hidden" : "contents"}>{children}</div>
        {!asking && !silent && <QuickChat />}
      </main>
    </div>
  );
}
