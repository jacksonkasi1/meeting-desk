import { ArrowUp } from "lucide-react";
import type { KeyboardEvent } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { AssistantButton } from "@/features/assistant/assistant-button";
import { askAssistant, useAssistant } from "@/stores/assistant";

const SUGGESTION = "What did I miss?";

/** Inline Assistant field inside the floating bar; collapses to an icon when narrow. */
export function BarAsk() {
  const open = useAssistant((s) => s.open);
  const draft = useAssistant((s) => s.draft);
  if (open) return null;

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
    <>
      <span className="flex shrink-0 @2xl:hidden">
        <AssistantButton />
      </span>
      <div className="hidden h-8 min-w-0 flex-1 items-center gap-1 rounded-full bg-field pl-3 pr-1 transition-colors focus-within:ring-2 focus-within:ring-focus @2xl:flex">
        <input
          type="text"
          aria-label="Ask anything"
          placeholder="Ask anything…"
          value={draft}
          onChange={(event) => useAssistant.setState({ draft: event.target.value })}
          onKeyDown={onKeyDown}
          className="min-w-0 flex-1 bg-transparent text-label text-ink outline-none placeholder:text-muted"
        />
        {draft.trim() ? (
          <IconButton
            label="Send"
            variant="primary"
            onClick={() => submit()}
            className="size-6 shrink-0 rounded-full [&_svg]:size-3.5"
          >
            <ArrowUp />
          </IconButton>
        ) : (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => submit(SUGGESTION)}
            className="h-6 shrink-0 rounded-full px-2 text-caption font-normal text-muted hover:text-ink"
          >
            {SUGGESTION}
          </Button>
        )}
      </div>
    </>
  );
}
