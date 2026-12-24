import { StickyNote } from "lucide-react";
import { useAttachedNotes } from "@/hooks/use-attached-notes";
import { ago } from "@/lib/format";
import { ROW, ROW_BUTTON } from "@/lib/row-styles";
import { windows } from "@/services/windows";
import { titleOf } from "@/stores/quick-notes";
import { attempt } from "@/stores/toasts";

/** Quick notes that were added to this meeting. Each opens where it is written. */
export function AttachedNotes({ meetingId }: { meetingId: string }) {
  const notes = useAttachedNotes(meetingId);
  if (notes.length === 0) return null;
  return (
    <section aria-label="Quick notes" className="mt-6 border-t border-line pt-3">
      <h2 className="mb-1 text-label font-medium text-muted">Quick notes</h2>
      <ul className="-mx-2.5 space-y-0.5">
        {notes.map((note) => (
          <li key={note.id} className={ROW}>
            <StickyNote aria-hidden className="size-4 shrink-0 text-muted" />
            <div className="flex min-w-0 flex-1 items-baseline gap-2">
              <button
                type="button"
                onClick={() => void attempt(() => windows.openQuickNotes(note.id))}
                className={`${ROW_BUTTON} text-label`}
              >
                {titleOf(note)}
              </button>
              <span className="shrink-0 text-caption text-muted">{ago(note.updatedAtMs)}</span>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
