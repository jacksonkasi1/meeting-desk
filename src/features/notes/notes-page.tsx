import { memo, useRef } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import { errorText } from "@/lib/error-text";
import { isEmpty } from "@/lib/note-blocks";
import type { NotesDraft } from "@/stores/notes";
import { PictureBlock } from "./picture-block";
import { TextBlock } from "./text-block";
import { useNoteEditor } from "./use-note-editor";
import { useNotes } from "./use-notes";

interface NotesPageProps {
  meetingId: string;
  className?: string;
}

/** Memoised: the recording around it updates ten times a second. */
export const NotesPage = memo(function NotesPage({ meetingId, className }: NotesPageProps) {
  const { draft, error, reload } = useNotes(meetingId);
  if (draft) return <Editor meetingId={meetingId} draft={draft} className={className} />;
  if (!error) return null;
  // Writing now could replace notes that only failed to load.
  return <ErrorNote error={error} action={<Button size="sm" onClick={reload}>Try again</Button>} />;
});

/** A blank page to write on. It saves by itself. */
function Editor({ meetingId, draft, className }: NotesPageProps & { draft: NotesDraft }) {
  const { blocks, pictures, problem } = draft;
  const page = useRef<HTMLDivElement>(null);
  const editor = useNoteEditor(page, meetingId, draft);
  const empty = isEmpty(blocks);
  const numbered = blocks.filter((block) => block.kind === "picture").map((block) => block.key);
  return (
    <div className={cn("flex min-h-full flex-col", className)}>
      <div ref={page}>
        {blocks.map((block, index) => {
          const number = numbered.indexOf(block.key) + 1;
          if (block.kind === "picture") {
            return (
              <PictureBlock
                key={block.key}
                meetingId={meetingId}
                picture={pictures[block.key] ?? null}
                label={`Picture ${number}`}
                onRemove={() => editor.remove(block.key)}
              />
            );
          }
          return (
            <TextBlock
              key={block.key}
              id={block.key}
              label={index === 0 ? "My notes" : `My notes after picture ${index / 2}`}
              text={block.text}
              placeholder={empty ? "Write, or paste a link or a picture" : undefined}
              onChange={(text) => editor.write(block, text)}
              onKeyDown={editor.onKeyDown}
              onPaste={editor.onPaste}
              onBeforeInput={editor.onBeforeInput}
            />
          );
        })}
      </div>
      {/* The rest of the page. The keyboard reaches the text itself. */}
      <div aria-hidden onClick={editor.writeAtEnd} className="min-h-10 flex-1 cursor-text" />
      {problem && (
        <p role="status" className="sticky bottom-0 bg-canvas py-2 text-caption text-warn-text">
          Not saved yet, trying again. {errorText(problem)}
        </p>
      )}
    </div>
  );
}
