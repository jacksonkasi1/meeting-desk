import { type FormEvent, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Field } from "@/components/ui/field";
import { FIELD } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { cn } from "@/lib/cn";
import type { MemoryKind, MemoryNote } from "@/types";

/** As long as one may be; the same number as in Rust. */
const MOST = 600;

const KINDS: { value: MemoryKind; label: string }[] = [
  { value: "rule", label: "A rule to follow" },
  { value: "example", label: "A text that sounds like me" },
];

interface MemoryDialogProps {
  /** The one being changed. None for a new one. */
  note?: MemoryNote;
  onSave: (note: MemoryNote) => void;
  onClose: () => void;
}

/** Asks for one thing to remember. Mount to open. */
export function MemoryDialog({ note, onSave, onClose }: MemoryDialogProps) {
  const id = useId();
  const [kind, setKind] = useState<MemoryKind>(note?.kind ?? "rule");
  const [text, setText] = useState(note?.text ?? "");
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (text.trim() === "") return;
    onSave({ kind, text: text.trim() });
    onClose();
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={note ? "Edit what is remembered" : "Add to writing memory"}
      className="max-w-md"
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" type="submit" form={id} disabled={text.trim() === ""}>
            {note ? "Save" : "Add"}
          </Button>
        </>
      }
    >
      <form id={id} onSubmit={submit} className="space-y-4">
        <Field label="What it is">
          <Select label="What it is" value={kind} options={KINDS} onChange={setKind} className="w-full" />
        </Field>
        <Field
          label={kind === "rule" ? "The rule" : "The text"}
          htmlFor={`${id}-text`}
          hint={
            kind === "rule"
              ? "Such as: I sign off with “Thanks, Sam”."
              : "Something you wrote and like. New versions take its tone, not its content."
          }
        >
          <textarea
            id={`${id}-text`}
            dir="auto"
            autoFocus
            rows={5}
            maxLength={MOST}
            value={text}
            onChange={(event) => setText(event.target.value)}
            className={cn(FIELD, "block w-full resize-y px-2.5 py-1.5")}
          />
        </Field>
      </form>
    </Dialog>
  );
}
