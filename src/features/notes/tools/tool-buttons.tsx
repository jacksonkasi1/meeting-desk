import { CaseSensitive, Sparkles } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { MicButton } from "@/features/dictation/mic-button";
import { notesText } from "@/lib/note-blocks";
import { draftOf } from "@/stores/notes";
import { type TextKey, textOf } from "@/stores/texts";
import { useWritingTools } from "@/stores/writing-tools";
import { CopyPill } from "./copy-pill";
import { HistoryButton } from "./history-button";
import { ROUND } from "./round";

/** The meeting has a microphone too, so each says what it is for. */
const DICTATE = { notes: "Dictate into my notes", summary: "Dictate into the summary", quick: "Dictate into this note" };

interface ToolButtonsProps {
  textKey: TextKey;
  empty: boolean;
  more?: ReactNode;
  /** Opens the bar that changes the words. Without it there is no button. */
  onAsk?: () => void;
  asking: boolean;
  askRef: Ref<HTMLButtonElement>;
}

/** The round buttons at the lower edge of a text. */
export function ToolButtons({ textKey, empty, more, onAsk, asking, askRef }: ToolButtonsProps) {
  const { format, toggleFormat } = useWritingTools();
  const { meetingId, part } = textOf(textKey);
  return (
    <div role="group" aria-label="Text tools" className="flex items-center gap-1.5">
      <MicButton field={textKey} label={DICTATE[part]} className={ROUND} />
      {part === "summary" && <HistoryButton meetingId={meetingId} />}
      {more}
      {onAsk && (
        <IconButton ref={askRef} label="Transforms" aria-expanded={asking} onClick={onAsk} className={ROUND}>
          <Sparkles />
        </IconButton>
      )}
      <IconButton label="Formatting" aria-pressed={format} onClick={toggleFormat} className={ROUND}>
        <CaseSensitive />
      </IconButton>
      {!empty && <CopyPill text={() => notesText(draftOf(textKey)?.blocks ?? [])} />}
    </div>
  );
}
