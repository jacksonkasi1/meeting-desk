import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useAssistant } from "@/stores/assistant";
import { answerAgain } from "@/stores/assistant-talk";
import type { AssistantMessage, MessageState } from "@/types";
import { AnswerTools } from "./answer-tools";
import { Changes } from "./changes/changes";
import { RichText } from "./rich-text";
import { Sources } from "./sources";

interface AnswerProps {
  message: AssistantMessage;
  /** Only the newest answer can be written again. */
  last: boolean;
}

export function Answer({ message, last }: AnswerProps) {
  const { id, state, sources, changes } = message;
  const soFar = useAssistant((s) => (s.writing?.messageId === id ? s.writing.text : ""));
  const progress = PROGRESS[state.kind];
  const text = progress ? soFar || message.text : message.text;
  return (
    <div className="group/answer">
      <span className="sr-only">The Assistant answered</span>
      {text && <RichText text={text} sources={sources} unfinished={!!progress} />}
      {progress && !text && (
        <p className="animate-late-in">
          <span className="animate-pulse text-muted">{progress}</span>
        </p>
      )}
      {state.kind === "failed" && (
        <ErrorNote error={state.error} className="mt-2" action={last && <TryAgain id={id} />} />
      )}
      {state.kind === "stopped" && (
        <p className="mt-2 flex items-center gap-2 text-label text-muted">
          Stopped {last && <TryAgain id={id} />}
        </p>
      )}
      {changes.length > 0 && <Changes messageId={id} changes={changes} />}
      {sources.length > 1 && <Sources sources={sources} />}
      {!progress && text && <AnswerTools message={message} last={last} />}
    </div>
  );
}

/** Shown until there are words to show. */
const PROGRESS: Partial<Record<MessageState["kind"], string>> = {
  waiting: "Getting ready…",
  reading: "Reading your meetings…",
  writing: "Writing…",
};

function TryAgain({ id }: { id: string }) {
  return (
    <Button size="sm" onClick={() => void answerAgain(id)}>
      Try again
    </Button>
  );
}
