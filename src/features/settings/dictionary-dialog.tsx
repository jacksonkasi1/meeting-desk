import { type FormEvent, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Field } from "@/components/ui/field";
import { FIELD, Input } from "@/components/ui/input";
import { Note } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import type { DictionaryWord } from "@/types";
import { LONGEST_WORD, problemOf, tidied } from "./dictionary-words";

interface DictionaryDialogProps {
  /** The word being changed. None for a new one. */
  word?: DictionaryWord;
  others: DictionaryWord[];
  onSave: (word: DictionaryWord) => void;
  onClose: () => void;
}

/** Asks for one word. Mount to open. */
export function DictionaryDialog({ word, others, onSave, onClose }: DictionaryDialogProps) {
  const id = useId();
  const [write, setWrite] = useState(word?.write ?? "");
  const [heard, setHeard] = useState(word?.heard ?? "");
  const [problem, setProblem] = useState<string | null>(null);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const found = problemOf({ heard, write }, others);
    setProblem(found);
    if (found) return;
    onSave(tidied({ heard, write }));
    onClose();
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={word ? "Edit word" : "Add word"}
      className="max-w-sm"
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" type="submit" form={id} disabled={write.trim() === ""}>
            {word ? "Save" : "Add"}
          </Button>
        </>
      }
    >
      <form id={id} onSubmit={submit} className="space-y-4">
        <Field label="Write it as" htmlFor={`${id}-write`} hint="A name or word, spelled the way you want it.">
          <Input
            id={`${id}-write`}
            dir="auto"
            autoFocus
            maxLength={LONGEST_WORD}
            value={write}
            onChange={(event) => setWrite(event.target.value)}
          />
        </Field>
        <Field label="Heard as (optional)" htmlFor={`${id}-heard`} hint="What appears instead. Separate several with commas: cube a flow, queue flow.">
          <textarea
            id={`${id}-heard`}
            dir="auto"
            rows={3}
            value={heard}
            onChange={(event) => setHeard(event.target.value)}
            className={cn(FIELD, "block w-full resize-y px-2.5 py-1.5")}
          />
        </Field>
        {problem && <Note tone="warn" role="alert">{problem}</Note>}
      </form>
    </Dialog>
  );
}
