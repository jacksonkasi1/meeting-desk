import type { Editor } from "@tiptap/react";
import { Check } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import { Floating } from "./floating";
import type { EditedLink } from "./use-link-editing";

interface LinkEditorProps {
  editor: Editor;
  link: EditedLink;
  onSave: (typed: string) => boolean;
  onClose: () => void;
}

export function LinkEditor({ editor, link, onSave, onClose }: LinkEditorProps) {
  const [typed, setTyped] = useState(link.href.replace(/^mailto:/, ""));
  const [wrong, setWrong] = useState(false);
  const hint = useId();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!onSave(typed)) setWrong(true);
  };
  return (
    <Floating editor={editor} label="Link" role="dialog" at={link} onClose={onClose} takesKeyboard className="w-80 p-2">
      <form onSubmit={submit} className="flex items-center gap-1">
        <Input
          aria-label="Address"
          aria-invalid={wrong}
          aria-describedby={wrong ? hint : undefined}
          placeholder="Paste or type an address"
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setWrong(false);
          }}
        />
        <IconButton type="submit" label="Save link" hint="Save link ⏎">
          <Check />
        </IconButton>
      </form>
      {wrong && (
        <p id={hint} role="alert" className="px-1 pt-2 text-caption text-warn-text">
          Type a web or email address, such as example.com.
        </p>
      )}
    </Floating>
  );
}
