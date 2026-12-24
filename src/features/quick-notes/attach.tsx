import { AudioLines } from "lucide-react";
import { useEffect, useState } from "react";
import { Dialog } from "@/components/ui/dialog";
import { SearchInput } from "@/components/ui/search-input";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { dateTime } from "@/lib/format";
import { ROW, ROW_BUTTON } from "@/lib/row-styles";
import { quickNotes } from "@/services/quick-notes";
import { useLibrary } from "@/stores/library";
import { attempt, notify } from "@/stores/toasts";
import type { Meeting } from "@/types";

/** The one that is being recorded is most likely meant. */
const recordingFirst = (a: Meeting, b: Meeting) => Number(b.status === "recording") - Number(a.status === "recording");

/** Asks which meeting a quick note belongs to. It stays a quick note. */
export function AttachDialog({ noteId, onClose }: { noteId: string; onClose: () => void }) {
  const [filter, setFilter] = useState("");
  const meetings = useLibrary((s) => s.meetings);
  useEffect(() => void useLibrary.getState().load(), []);
  const wanted = filter.trim().toLowerCase();
  const found = meetings?.filter(({ title }) => title.toLowerCase().includes(wanted)).toSorted(recordingFirst);
  const add = async ({ id, title }: Meeting) => {
    const added = await attempt(async () => {
      await quickNotes.attach(noteId, id);
      return true;
    });
    if (!added) return;
    onClose();
    notify(`Added to “${title}”`);
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title="Add to a meeting"
      description="The note stays here and is shown in that meeting too."
    >
      <SearchInput autoFocus label="Find a meeting" placeholder="Find a meeting" value={filter} onChange={setFilter} />
      <ul aria-label="Meetings" onKeyDown={onArrowKeys} className="mt-2 max-h-list space-y-0.5">
        {found?.map((meeting) => (
          <li key={meeting.id} className={ROW}>
            <AudioLines aria-hidden className="size-4 shrink-0 text-muted" />
            <div className="min-w-0 flex-1">
              <button type="button" data-nav-item onClick={() => void add(meeting)} className={ROW_BUTTON}>
                {meeting.title}
              </button>
              <p className="text-caption text-muted">
                {meeting.status === "recording" ? "Recording now" : dateTime(meeting.createdAtMs)}
              </p>
            </div>
          </li>
        ))}
      </ul>
      {found?.length === 0 && (
        <p className="px-1 text-label text-muted">{meetings?.length ? "No match" : "No meetings yet"}</p>
      )}
    </Dialog>
  );
}
