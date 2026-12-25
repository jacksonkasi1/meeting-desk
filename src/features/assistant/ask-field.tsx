import { ArrowUp, Square } from "lucide-react";
import type { KeyboardEvent, ReactNode, Ref } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { askAssistant, useAssistant } from "@/stores/assistant";
import { isAnswering } from "@/stores/assistant-state";
import { stop } from "@/stores/assistant-talk";

interface AskFieldProps {
  /** A question that is sent with one click. It gives way to what is typed. */
  suggestion?: string | null;
  placeholder?: string;
  className?: string;
  /** Asks the question. Unless given, the answer opens in the Assistant. */
  ask?: (text: string) => void;
  /** A person turned to the field: went into it, clicked it or typed. */
  onTurn?: () => void;
  /** Stands at the end of the field, and in place of the suggestion. */
  end?: ReactNode;
  /** Nothing can answer; the place that shows the field says why. */
  silent?: boolean;
  ref?: Ref<HTMLInputElement>;
}

const ROUND = "size-7 shrink-0 rounded-full [&_svg]:size-4";

/** One line to ask from, with the same words in it as every other field of the Assistant. */
export function AskField({
  suggestion = "What did I miss?",
  placeholder = "Ask anything…",
  className,
  ask = askAssistant,
  onTurn,
  end,
  silent = false,
  ref,
}: AskFieldProps) {
  const draft = useAssistant((s) => s.draft);
  const asking = useAssistant((s) => s.asking);
  const answering = useAssistant((s) => isAnswering(s.conversation));
  const submit = (text = draft) => {
    if (text.trim() && !silent) ask(text);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
    event.preventDefault();
    submit();
  };
  return (
    <div
      className={cn(
        "flex h-8 min-w-0 flex-1 items-center gap-1 rounded-full bg-field pl-3 pr-1 transition-colors focus-within:ring-2 focus-within:ring-focus",
        className,
      )}
    >
      <input
        ref={ref}
        type="text"
        aria-label="Ask anything"
        placeholder={placeholder}
        value={draft}
        onFocus={onTurn}
        onClick={onTurn}
        onChange={(event) => {
          useAssistant.setState({ draft: event.target.value });
          onTurn?.();
        }}
        onKeyDown={onKeyDown}
        className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-muted"
      />
      {end}
      {answering ? (
        <IconButton label="Stop" variant="secondary" onClick={stop} className={ROUND}>
          <Square className="fill-current" />
        </IconButton>
      ) : draft.trim() ? (
        <IconButton
          label="Send"
          shortcut="Return"
          variant="primary"
          disabled={asking || silent}
          onClick={() => submit()}
          className={ROUND}
        >
          <ArrowUp />
        </IconButton>
      ) : (
        !end && suggestion && !silent && (
          <Button
            size="sm"
            disabled={asking}
            onClick={() => submit(suggestion)}
            className="shrink-0 rounded-full px-3 text-caption"
          >
            {suggestion}
          </Button>
        )
      )}
    </div>
  );
}
