import { ArrowUp } from "lucide-react";
import type { KeyboardEvent } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { askAssistant, useAssistant } from "@/stores/assistant";

interface AskFieldProps {
  /** A question that is sent with one click. */
  suggestion?: string;
  placeholder?: string;
  className?: string;
}

/** One line to ask from. The answer opens in the Assistant. */
export function AskField({
  suggestion = "What did I miss?",
  placeholder = "Ask anything…",
  className,
}: AskFieldProps) {
  const draft = useAssistant((s) => s.draft);
  const submit = (text = draft) => {
    if (!text.trim()) return;
    askAssistant(text);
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
        type="text"
        aria-label="Ask anything"
        placeholder={placeholder}
        value={draft}
        onChange={(event) => useAssistant.setState({ draft: event.target.value })}
        onKeyDown={onKeyDown}
        className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-muted"
      />
      {draft.trim() ? (
        <IconButton
          label="Send"
          variant="primary"
          onClick={() => submit()}
          className="size-7 shrink-0 rounded-full [&_svg]:size-4"
        >
          <ArrowUp />
        </IconButton>
      ) : (
        <Button
          size="sm"
          onClick={() => submit(suggestion)}
          className="shrink-0 rounded-full px-3 text-caption"
        >
          {suggestion}
        </Button>
      )}
    </div>
  );
}
