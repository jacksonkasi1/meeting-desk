import { type FormEvent, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Field } from "@/components/ui/field";
import { FIELD, Input } from "@/components/ui/input";
import { Note } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import type { DictionaryWord, VoiceShortcut } from "@/types";
import { hintOf, LONGEST_PHRASE, LONGEST_TEXT, problemOf, tidied } from "./voice-shortcut-words";

interface VoiceShortcutDialogProps {
  /** The one being changed. None for a new one. */
  shortcut?: VoiceShortcut;
  others: VoiceShortcut[];
  dictionary: DictionaryWord[];
  onSave: (shortcut: VoiceShortcut) => void;
  onClose: () => void;
}

/** Asks for the words and the text. Mount to open. */
export function VoiceShortcutDialog({ shortcut, others, dictionary, onSave, onClose }: VoiceShortcutDialogProps) {
  const id = useId();
  const [say, setSay] = useState(shortcut?.say ?? "");
  const [write, setWrite] = useState(shortcut?.write ?? "");
  const [problem, setProblem] = useState<string | null>(null);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const next = tidied({ say, write });
    const found = problemOf(next, others, dictionary);
    setProblem(found);
    if (found) return;
    onSave(next);
    onClose();
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={shortcut ? "Edit shortcut" : "Add shortcut"}
      className="max-w-md"
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" type="submit" form={id} disabled={!say.trim() || !write.trim()}>
            {shortcut ? "Save" : "Add"}
          </Button>
        </>
      }
    >
      <form id={id} onSubmit={submit} className="space-y-4">
        <Field label="When I say" htmlFor={`${id}-say`} hint={<span role="status">{hintOf(say)}</span>}>
          <Input
            id={`${id}-say`}
            dir="auto"
            autoFocus
            maxLength={LONGEST_PHRASE}
            value={say}
            onChange={(event) => setSay(event.target.value)}
          />
        </Field>
        <Field
          label="Write this"
          htmlFor={`${id}-write`}
          hint="Written exactly like this. Don't put passwords here."
        >
          <textarea
            id={`${id}-write`}
            dir="auto"
            rows={5}
            maxLength={LONGEST_TEXT}
            value={write}
            onChange={(event) => setWrite(event.target.value)}
            className={cn(FIELD, "block w-full resize-y px-2.5 py-1.5")}
          />
        </Field>
        {problem && <Note tone="warn" role="alert">{problem}</Note>}
      </form>
    </Dialog>
  );
}
