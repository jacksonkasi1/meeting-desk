import { NotebookPen, RotateCcw } from "lucide-react";
import { CopyButton } from "@/components/ui/copy-button";
import { IconButton } from "@/components/ui/icon-button";
import { useInView } from "@/stores/assistant-state";
import { answerAgain } from "@/stores/assistant-talk";
import type { AssistantMessage } from "@/types";
import { insertIntoNotes } from "./insert-into-notes";
import { withoutSources } from "./markdown";

const LOOK = "size-titlebar [&_svg]:size-3.5";

/** What can be done with an answer. Quiet until it is pointed at. */
export function AnswerTools({ message, last }: { message: AssistantMessage; last: boolean }) {
  const seen = useInView();
  const { id, text, state, changes } = message;
  const plain = withoutSources(text).trim();
  // Writing it again would take away the way to undo what was applied.
  const again = last && state.kind === "done" && !changes.some((c) => c.state === "applied");
  return (
    <div className="mt-1 -ml-1.5 flex h-titlebar gap-0.5 opacity-0 transition-opacity group-focus-within/answer:opacity-100 group-hover/answer:opacity-100">
      <CopyButton text={() => plain} className={LOOK} />
      {seen && (
        <IconButton
          label="Insert into my thoughts"
          className={LOOK}
          onClick={() => void insertIntoNotes(seen.focus, plain)}
        >
          <NotebookPen />
        </IconButton>
      )}
      {again && (
        <IconButton label="Answer again" className={LOOK} onClick={() => void answerAgain(id)}>
          <RotateCcw />
        </IconButton>
      )}
    </div>
  );
}
