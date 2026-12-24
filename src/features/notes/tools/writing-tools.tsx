import type { Editor } from "@tiptap/react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { DictationHere } from "@/features/dictation/dictation-here";
import { useDictationHere } from "@/features/dictation/here";
import { isEmpty } from "@/lib/note-blocks";
import { useNotesStore } from "@/stores/notes";
import { type TextKey, textOf } from "@/stores/texts";
import { useWritingTools } from "@/stores/writing-tools";
import { SaveState } from "../editor/save-state";
import { BAR } from "./bar";
import { Decision } from "./decision";
import { Dock } from "./dock";
import { FormatBar } from "./format-bar";
import { ToolButtons } from "./tool-buttons";
import { TransformPanel } from "./transform-panel";
import { useDecision } from "./use-decision";

interface WritingToolsProps {
  editor: Editor;
  textKey: TextKey;
  onLink: () => void;
  /** An earlier text is on the page instead, and these would change the one that is not to be seen. */
  hidden: boolean;
  /** What else can be done with this kind of text, once there is some. */
  more?: ReactNode;
}

/**
 * What can be done with a text, at the lower edge of its page: small buttons
 * that lie over it, or in their place a bar to change the words with.
 */
export function WritingTools({ editor, textKey, onLink, hidden, more }: WritingToolsProps) {
  const format = useWritingTools((s) => s.format);
  const [asking, setAsking] = useState(false);
  const { decision, startChecklist } = useDecision(editor, textKey);
  const empty = useNotesStore((s) => isEmpty(s.drafts[textKey]?.blocks ?? []));
  const dictated = useDictationHere((s) => s.field === textKey);
  const opener = useRef<HTMLButtonElement>(null);
  const returning = useRef(false);
  // They are questions to the Assistant, which knows only meetings.
  const transforms = !empty && textOf(textKey).meetingId !== null;
  const panel = asking && transforms;
  const deciding = decision !== null && !decision.applied;
  const docked = !hidden && (panel || deciding);
  const away = docked || hidden;

  const close = () => {
    // Who is writing goes on writing.
    returning.current = !editor.isFocused;
    setAsking(false);
  };
  // Only now can the button take the keyboard again.
  useEffect(() => {
    if (away || !returning.current) return;
    returning.current = false;
    opener.current?.focus({ preventScroll: true });
  }, [away]);

  const dictation = dictated && (
    <div className="flex min-w-0 flex-1 basis-80 justify-center">
      <DictationHere field={textKey} />
    </div>
  );
  const beside = (): ReactNode => {
    if (dictation) return dictation;
    if (decision) return <Decision {...decision} className={BAR} />;
    return format && <FormatBar editor={editor} onLink={onLink} />;
  };
  const shown = !away && beside();
  return (
    <div data-bottom-bar className="writing-tools">
      <div className="writing-tools-row" inert={away} aria-hidden={away || undefined}>
        {!away && <SaveState textKey={textKey} />}
        {shown && <div className="min-w-0 flex-1 basis-80">{shown}</div>}
        <ToolButtons
          textKey={textKey}
          more={!empty && more}
          empty={empty}
          onAsk={transforms ? () => setAsking(true) : undefined}
          asking={panel}
          askRef={opener}
        />
      </div>
      <Dock open={docked}>
        {docked && <SaveState textKey={textKey} />}
        {dictation && <div className="pb-2">{dictation}</div>}
        {decision && <Decision {...decision} withoutClose={panel} />}
        {/* Only the decision, so that more of what is proposed can be read. */}
        {panel && !deciding && (
          <div className={decision ? "pt-2" : undefined}>
            <TransformPanel editor={editor} textKey={textKey} onChecklist={startChecklist} onClose={close} />
          </div>
        )}
      </Dock>
    </div>
  );
}
