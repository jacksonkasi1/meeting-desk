import type { Editor } from "@tiptap/react";
import { ArrowUp, LoaderCircle, Shuffle } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { errorText } from "@/lib/error-text";
import { openAssistant } from "@/stores/assistant";
import { stop } from "@/stores/assistant-talk";
import { useSummaryModelMissing } from "@/stores/models";
import type { TextKey } from "@/stores/texts";
import { TRANSFORMS } from "./transforms";
import { useTransform } from "./use-transform";

interface TransformCardProps {
  editor: Editor;
  textKey: TextKey;
  onChecklist: () => void;
}

/** Other words for what is selected, or for all of it. The Assistant writes them. */
export function TransformCard({ editor, textKey, onChecklist }: TransformCardProps) {
  const { working, busy, said, failed, choose, ask } = useTransform(editor, textKey, onChecklist);
  const missing = useSummaryModelMissing();
  const [page, setPage] = useState(0);
  const [question, setQuestion] = useState("");
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!question.trim() || busy) return;
    ask(question.trim());
    setQuestion("");
  };
  if (missing) {
    return (
      <section aria-label="Transforms" className={`${CARD} flex flex-wrap items-center gap-2`}>
        <p className="flex-1 px-1 text-label text-muted">To change the wording, choose a model for the Assistant.</p>
        <ChooseSummaryModel size="sm" />
      </section>
    );
  }
  return (
    <section aria-label="Transforms" className={CARD}>
      {working ? (
        <p role="status" className="flex h-7 items-center gap-2 px-1 text-label text-muted">
          <LoaderCircle aria-hidden className="size-4 animate-spin" /> Writing a suggestion…
          <Button size="sm" variant="ghost" onClick={stop} className="ml-auto">
            Stop
          </Button>
        </p>
      ) : (
        // The selection stays, for it is what is meant.
        <div onMouseDown={(event) => event.preventDefault()} className="flex flex-wrap items-center gap-1.5">
          {(TRANSFORMS[page] ?? []).map((transform) => (
            <Button key={transform.label} size="sm" disabled={busy} onClick={() => choose(transform)} className="rounded-full">
              {transform.label}
            </Button>
          ))}
          <IconButton
            label="Other suggestions"
            onClick={() => setPage((page + 1) % TRANSFORMS.length)}
            className="size-7 rounded-full [&_svg]:size-4"
          >
            <Shuffle />
          </IconButton>
        </div>
      )}
      {!working && (said ?? failed) && (
        <p role="status" className="flex items-end gap-2 px-1 pt-2 text-label text-muted">
          <span className="line-clamp-2 flex-1">{failed ? errorText(failed) : said}</span>
          <Button variant="link" onClick={openAssistant}>
            Open Assistant
          </Button>
        </p>
      )}
      <form onSubmit={submit} className="mt-2 flex items-center gap-1">
        <Input
          aria-label="Follow up or ask a question"
          placeholder="Follow up or ask a question"
          value={question}
          onChange={(event) => setQuestion(event.target.value)}
        />
        <IconButton type="submit" label="Ask" shortcut="Return" disabled={!question.trim() || busy}>
          <ArrowUp />
        </IconButton>
      </form>
    </section>
  );
}

const CARD = "rounded-card bg-raised p-2 shadow-pop animate-fade-in";
