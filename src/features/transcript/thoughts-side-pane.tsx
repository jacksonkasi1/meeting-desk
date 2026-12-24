import { ResizeHandle } from "@/components/ui/resize-handle";
import { NotesPage } from "@/features/notes/notes-page";
import { useResizable } from "@/hooks/use-resizable";

const LEAST = 340;
/** What the transcript or the summary keeps. */
const WORDS = 460;

/** Shown beside Transcript or Summary when side-by-side mode is active on a wide page. */
export function ThoughtsSidePane({ meetingId, room }: { meetingId: string; room: number }) {
  const { width, handle } = useResizable({
    key: "thoughts-width",
    initial: Math.round((room * 7) / 16),
    min: LEAST,
    max: room - WORDS,
    side: "left",
  });
  return (
    <section
      aria-label="My thoughts"
      style={{ width }}
      className="@container relative flex min-h-0 shrink-0 flex-col border-l border-line"
    >
      <ResizeHandle label="Width of My thoughts" {...handle} />
      <h2 className="shrink-0 px-6 pt-4 pb-1 text-label font-medium text-muted">My thoughts</h2>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-6">
        <NotesPage meetingId={meetingId} className="flex-1 pb-6" />
      </div>
    </section>
  );
}
