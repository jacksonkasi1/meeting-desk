import type { ReactNode } from "react";
import { useAssistant } from "@/stores/assistant";
import { AskLine } from "./ask-line";
import { AssistantView } from "./assistant-view";

interface FrameProps {
  header: ReactNode;
  children: ReactNode;
  /** There is no meeting to ask about yet. */
  silent?: boolean;
}

/** The page inside the window, with the question line below it. */
export function Frame({ header, children, silent = false }: FrameProps) {
  const asking = useAssistant((s) => s.open) && !silent;
  return (
    <div className="flex h-full flex-col overflow-clip bg-sidebar">
      {header}
      <main className="mx-2 mb-2 flex min-h-0 flex-1 flex-col overflow-clip rounded-panel border border-line bg-canvas">
        {asking ? <AssistantView /> : children}
        {!asking && !silent && <AskLine />}
      </main>
    </div>
  );
}
