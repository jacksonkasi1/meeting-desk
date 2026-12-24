import type { Editor } from "@tiptap/react";
import { CaseSensitive, Sparkles } from "lucide-react";
import type { ReactNode } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { DictationHere } from "@/features/dictation/dictation-here";
import { useDictationHere } from "@/features/dictation/here";
import { MicButton } from "@/features/dictation/mic-button";
import { isEmpty, notesText } from "@/lib/note-blocks";
import { draftOf, useNotesStore } from "@/stores/notes";
import { type TextKey, textOf } from "@/stores/texts";
import { useWritingTools } from "@/stores/writing-tools";
import { SaveState } from "../editor/save-state";
import { CopyPill } from "./copy-pill";
import { Decision } from "./decision";
import { FormatBar } from "./format-bar";
import { HistoryButton } from "./history-button";
import { ROUND } from "./round";
import { TransformCard } from "./transform-card";
import { useChecklist } from "./use-checklist";
import { useSuggestion } from "./use-suggestion";

/** The meeting has a microphone too, so each says what it is for. */
const DICTATE = { notes: "Dictate into my thoughts", summary: "Dictate into the summary", quick: "Dictate into this note" };

interface WritingToolsProps {
  editor: Editor;
  textKey: TextKey;
  onLink: () => void;
  /** What else can be done with this kind of text, once there is some. */
  more?: ReactNode;
}

/** What can be done with a text, quietly over its lower edge. The last line is never under it. */
export function WritingTools({ editor, textKey, onLink, more }: WritingToolsProps) {
  const { bar, toggle } = useWritingTools();
  const suggestion = useSuggestion(editor, textKey);
  const checklist = useChecklist(editor);
  const empty = useNotesStore((s) => isEmpty(s.drafts[textKey]?.blocks ?? []));
  const dictated = useDictationHere((s) => s.field === textKey);
  const { meetingId, part } = textOf(textKey);
  // They are questions to the Assistant, which knows only meetings.
  const transforms = !empty && meetingId !== null;

  const open = (): ReactNode => {
    if (dictated) {
      return (
        <div className="flex justify-center">
          <DictationHere field={textKey} />
        </div>
      );
    }
    if (checklist.step) {
      return (
        <Decision
          applied={checklist.step === "applied"}
          onApply={checklist.apply}
          onReject={checklist.close}
          onUndo={checklist.undo}
          onClose={checklist.close}
        />
      );
    }
    if (suggestion.count > 0 || suggestion.applied) {
      const { count, applied, busy, error, apply, reject, undo, close } = suggestion;
      return (
        <Decision
          applied={count === 0 && applied}
          count={count}
          busy={busy}
          error={error}
          onApply={() => void apply()}
          onReject={() => void reject()}
          onUndo={() => void undo()}
          onClose={close}
        />
      );
    }
    if (bar === "format") return <FormatBar editor={editor} onLink={onLink} />;
    if (bar === "transform" && transforms) {
      return <TransformCard editor={editor} textKey={textKey} onChecklist={checklist.start} />;
    }
    return null;
  };
  const shown = open();
  // Only the decision, so that more of what is proposed can be read.
  const deciding = !dictated && (checklist.step === "proposed" || suggestion.count > 0);
  return (
    <div data-bottom-bar className="writing-tools">
      <SaveState textKey={textKey} />
      {shown && <div className="min-w-0 flex-1 basis-80">{shown}</div>}
      {!deciding && (
        <div role="group" aria-label="Text tools" className="flex items-center gap-1.5">
          <MicButton field={textKey} label={DICTATE[part]} className={ROUND} />
          {part === "summary" && <HistoryButton meetingId={meetingId} />}
          {!empty && more}
          {transforms && (
            <IconButton
              label="Transforms"
              aria-pressed={bar === "transform"}
              onClick={() => toggle("transform")}
              className={ROUND}
            >
              <Sparkles />
            </IconButton>
          )}
          <IconButton label="Formatting" aria-pressed={bar === "format"} onClick={() => toggle("format")} className={ROUND}>
            <CaseSensitive />
          </IconButton>
          {!empty && <CopyPill text={() => notesText(draftOf(textKey)?.blocks ?? [])} />}
        </div>
      )}
    </div>
  );
}
