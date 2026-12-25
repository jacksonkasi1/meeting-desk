import type { Editor } from "@tiptap/react";
import { ArrowUp, LoaderCircle, Shuffle, X } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { DictateButton } from "@/features/dictation/dictate-button";
import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { useEscape } from "@/hooks/use-escape";
import { errorText } from "@/lib/error-text";
import { openAssistant } from "@/stores/assistant";
import { stop } from "@/stores/assistant-talk";
import { useAssistantModelMissing } from "@/stores/models";
import type { TextKey } from "@/stores/texts";
import { TRANSFORMS } from "./transforms";
import { useHeldSelection } from "./use-held-selection";
import { useTransform } from "./use-transform";

interface TransformPanelProps {
  editor: Editor;
  textKey: TextKey;
  onChecklist: () => void;
  onClose: () => void;
}

/** Other words for what is selected, or for all of it. The Assistant writes them. */
export function TransformPanel({ editor, textKey, onChecklist, onClose }: TransformPanelProps) {
  const { working, busy, said, failed, choose, ask } = useTransform(editor, textKey, onChecklist);
  const missing = useAssistantModelMissing();
  const [page, setPage] = useState(0);
  const [question, setQuestion] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const held = useHeldSelection(editor);
  useEffect(() => field.current?.focus({ preventScroll: true }), []);
  useEscape(onClose);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!question.trim() || busy) return;
    ask(question.trim());
    setQuestion("");
  };
  const close = (
    <IconButton label="Close" shortcut="Esc" onClick={onClose} className="size-7 [&_svg]:size-4">
      <X />
    </IconButton>
  );
  if (missing) {
    return (
      <section aria-label="Transforms" className="flex items-center gap-2">
        <p className="min-w-0 flex-1 px-1 text-label text-muted">To change the wording, choose a model for the Assistant.</p>
        <ChooseSummaryModel size="sm" />
        {close}
      </section>
    );
  }
  return (
    <section aria-label="Transforms" className="space-y-2">
      <div className="flex items-start gap-1">
        {working ? (
          <p role="status" className="flex h-7 min-w-0 flex-1 items-center gap-2 px-1 text-label text-muted">
            <LoaderCircle aria-hidden className="size-4 animate-spin" /> Writing a suggestion…
            <Button size="sm" variant="ghost" onClick={stop} className="ml-auto">
              Stop
            </Button>
          </p>
        ) : (
          // The selection stays, for it is what is meant.
          <div onMouseDown={(event) => event.preventDefault()} className="flex min-w-0 flex-1 flex-wrap items-center gap-1">
            {(TRANSFORMS[page] ?? []).map((transform) => (
              <Button key={transform.label} size="sm" disabled={busy} onClick={() => choose(transform)} className="rounded-full">
                {transform.label}
              </Button>
            ))}
          </div>
        )}
        <div onMouseDown={(event) => event.preventDefault()} className="flex">
          {!working && (
            <IconButton
              label="Other suggestions"
              onClick={() => setPage((page + 1) % TRANSFORMS.length)}
              className="size-7 [&_svg]:size-4"
            >
              <Shuffle />
            </IconButton>
          )}
          {close}
        </div>
      </div>
      {!working && (said ?? failed) && (
        <p role="status" className="flex items-end gap-2 px-1 text-label text-muted">
          <span className="line-clamp-2 flex-1">{failed ? errorText(failed) : said}</span>
          <Button variant="link" onClick={openAssistant}>
            Open Assistant
          </Button>
        </p>
      )}
      <form
        onSubmit={submit}
        className="flex items-center gap-0.5 rounded-control border border-field-line bg-field p-1 transition-colors focus-within:border-focus"
      >
        <input
          ref={field}
          autoComplete="off"
          aria-label="Follow up or ask a question"
          placeholder="Follow up or ask a question"
          value={question}
          onChange={(event) => setQuestion(event.target.value)}
          {...held}
          className="h-7 min-w-0 flex-1 bg-transparent px-2 outline-none placeholder:text-muted"
        />
        <DictateButton field={field} label="Dictate your question" className={SMALL} />
        <IconButton
          type="submit"
          label="Ask"
          shortcut="Return"
          variant="primary"
          disabled={!question.trim() || busy}
          className={SMALL}
        >
          <ArrowUp />
        </IconButton>
      </form>
    </section>
  );
}

const SMALL = "size-titlebar rounded-full [&_svg]:size-4";
