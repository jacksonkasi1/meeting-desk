import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useLatest } from "@/hooks/use-latest";

interface SegmentEditorProps {
  text: string;
  onSave: (text: string) => void;
  onCancel: () => void;
}

/** Enter saves, Escape cancels, and clicking away saves like Finder does. */
export function SegmentEditor({ text, onSave, onCancel }: SegmentEditorProps) {
  const [draft, setDraft] = useState(text);
  const field = useRef<HTMLTextAreaElement>(null);
  const done = useRef(false);

  useLayoutEffect(() => {
    const element = field.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${element.scrollHeight}px`;
  }, [draft]);

  useLayoutEffect(() => {
    field.current?.focus();
    field.current?.setSelectionRange(text.length, text.length);
    // Only when the editor opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const finish = (save: boolean) => {
    if (done.current) return;
    done.current = true;
    const next = draft.trim();
    if (save && next && next !== text) onSave(next);
    else onCancel();
  };

  // A shortcut can take the page away while the field has the keyboard, and
  // then it never loses it. What was typed is saved all the same.
  const leave = useLatest(() => {
    const next = draft.trim();
    if (!done.current && next && next !== text) onSave(next);
  });
  useEffect(() => leave, [leave]);

  const onKeyDown = (event: KeyboardEvent) => {
    // Enter also confirms a Hindi or Tamil input method's suggestion.
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter" && !event.shiftKey) finish(true);
    else if (event.key === "Escape") finish(false);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <textarea
      ref={field}
      rows={1}
      aria-label="Edit text"
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onKeyDown={onKeyDown}
      onBlur={() => document.hasFocus() && finish(true)}
      className="m-0 block w-full resize-none overflow-hidden bg-transparent p-0 text-reading leading-inherit outline-none"
    />
  );
}
