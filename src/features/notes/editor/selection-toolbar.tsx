import { type Editor, useEditorState } from "@tiptap/react";
import { Link as LinkIcon, Sparkles } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { askAbout } from "@/stores/assistant";
import { type TextKey, textOf } from "@/stores/texts";
import { Floating } from "./floating";
import { MARKS, PRESSED, toggleMark } from "./marks";
import { selectedWords } from "./selected";
import { StylePicker } from "./style-picker";
import { usePointerDown } from "./use-pointer-down";

const SHOWN = MARKS.filter(({ kind }) => kind !== "code");

interface SelectionToolbarProps {
  editor: Editor;
  textKey: TextKey;
  onLink: () => void;
}

/** What can be done with the selected words. Shown only while there are some. */
export function SelectionToolbar({ editor, textKey, onLink }: SelectionToolbarProps) {
  const selecting = usePointerDown(editor);
  const [closed, setClosed] = useState("");
  const { from, to, shown, linked, active } = useEditorState({
    editor,
    selector: ({ editor: { state, isFocused, isActive } }) => ({
      from: state.selection.from,
      to: state.selection.to,
      shown: isFocused && selectedWords(state) !== null,
      linked: isActive.call(editor, "link"),
      active: SHOWN.map(({ kind }) => isActive.call(editor, kind)),
    }),
  });
  const key = `${from}-${to}`;
  if (!shown || selecting || closed === key) return null;
  const { meetingId } = textOf(textKey);
  const ask = (about: string) => {
    const text = selectedWords(editor.state);
    if (text) askAbout({ text, segmentIds: [] }, about);
  };
  return (
    <Floating
      editor={editor}
      label="Format"
      role="toolbar"
      at={{ from, to }}
      side="top"
      align="center"
      onClose={() => setClosed(key)}
      className="flex items-center gap-0.5 p-1"
    >
      <StylePicker editor={editor} />
      <Divider />
      {SHOWN.map((mark, index) => (
        <IconButton
          key={mark.kind}
          label={mark.label}
          shortcut={mark.keys}
          aria-pressed={active[index]}
          onClick={() => toggleMark(editor, mark)}
          className={PRESSED}
        >
          <mark.icon />
        </IconButton>
      ))}
      <IconButton label="Link" shortcut="⌘K" aria-pressed={linked} onClick={onLink} className={PRESSED}>
        <LinkIcon />
      </IconButton>
      {/* The Assistant knows meetings, and not yet a note of its own. */}
      {meetingId !== null && (
        <>
          <Divider />
          <Button
            size="sm"
            variant="ghost"
            onClick={() => ask(meetingId)}
            className="gap-1.5 px-2 text-accent-text hover:text-accent-text"
          >
            <Sparkles /> Ask AI
          </Button>
        </>
      )}
    </Floating>
  );
}

const Divider = () => <span aria-hidden className="mx-1 h-5 w-px bg-line" />;
