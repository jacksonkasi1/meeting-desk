import type { Editor } from "@tiptap/react";
import { useState } from "react";
import { isAnswering, useAssistant } from "@/stores/assistant-state";
import type { TextKey } from "@/stores/texts";
import type { AppError } from "@/types";
import { askHere, transformHere } from "./ask-here";
import type { Transform } from "./transforms";

/** The way from a wish to a change that is shown in the text, or to why there is none. */
export function useTransform(editor: Editor, key: TextKey, onChecklist: () => void) {
  const answering = useAssistant((s) => s.asking || isAnswering(s.conversation));
  const last = useAssistant((s) => s.conversation?.messages.at(-1));
  const problem = useAssistant((s) => s.error);
  /** The answer to what was asked here. */
  const [asked, setAsked] = useState<string | null>(null);
  const [tried, setTried] = useState(false);

  const choose = async ({ ask }: Transform) => {
    if (!ask) return onChecklist();
    setTried(true);
    await transformHere(editor, key, ask);
    setAsked(useAssistant.getState().conversation?.messages.at(-1)?.id ?? null);
  };
  const mine = tried && asked !== null && last?.id === asked ? last : null;
  const failed: AppError | null = mine?.state.kind === "failed" ? mine.state.error : tried ? problem : null;
  return {
    working: tried && answering,
    /** An answer in words instead of a change. */
    said: mine?.state.kind === "done" && mine.changes.length === 0 ? mine.text : null,
    failed,
    choose: (transform: Transform) => void choose(transform),
    ask: (question: string) => {
      setTried(false);
      void askHere(editor, key, question);
    },
    busy: answering,
  };
}
