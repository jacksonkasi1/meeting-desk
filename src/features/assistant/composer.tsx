import { ArrowUp, Square } from "lucide-react";
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { ErrorNote } from "@/components/ui/note";
import { DictateButton } from "@/features/dictation/dictate-button";
import { useAssistant } from "@/stores/assistant";
import { isAnswering } from "@/stores/assistant-state";
import { send, stop } from "@/stores/assistant-talk";
import { ModelChip } from "./model-chip";
import { OnlineCaption } from "./online-caption";
import { QuoteLine } from "./quote-line";
import { ScopeChip } from "./scope-chip";

/** Where a person writes. It grows with the text. */
export function Composer() {
  const { draft, error, asking } = useAssistant();
  const answering = useAssistant((s) => isAnswering(s.conversation));
  const wantsKeyboard = useAssistant((s) => s.wantsKeyboard);
  const field = useRef<HTMLTextAreaElement>(null);

  useEffect(() => field.current?.focus(), [wantsKeyboard]);
  useLayoutEffect(() => {
    const element = field.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${element.scrollHeight}px`;
  }, [draft]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
    // Safari ends a composition before the Return that ended it arrives.
    if (event.nativeEvent.keyCode === 229) return;
    event.preventDefault();
    void send();
  };

  return (
    <div data-bottom-bar className="relative space-y-2">
      {error && <ErrorNote error={error} />}
      <div className="rounded-card border border-field-line bg-field transition-colors focus-within:border-focus">
        <QuoteLine />
        <textarea
          ref={field}
          rows={1}
          aria-label="Ask the Assistant"
          placeholder="Ask anything, or say what to change"
          value={draft}
          onChange={(event) => useAssistant.setState({ draft: event.target.value })}
          onKeyDown={onKeyDown}
          className="block max-h-48 w-full resize-none bg-transparent px-3 pt-2.5 pb-1 outline-none placeholder:text-muted"
        />
        <div className="flex items-center justify-between gap-2 p-1.5">
          <div className="flex min-w-0 flex-1 items-center">
            <ScopeChip />
            <ModelChip />
          </div>
          <DictateButton field={field} label="Dictate your question" className={SEND} />
          {answering ? (
            <IconButton label="Stop" variant="secondary" onClick={stop} className={SEND}>
              <Square className="fill-current" />
            </IconButton>
          ) : (
            <IconButton
              label="Send"
              shortcut="Return"
              variant="primary"
              disabled={!draft.trim() || asking}
              onClick={() => void send()}
              className={SEND}
            >
              <ArrowUp />
            </IconButton>
          )}
        </div>
      </div>
      <OnlineCaption />
    </div>
  );
}

const SEND = "size-titlebar rounded-full [&_svg]:size-4";
