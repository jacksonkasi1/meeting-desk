import { plural } from "@/lib/format";
import { canDelete } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt, notify } from "@/stores/toasts";
import type { Meeting } from "@/types";

/**
 * Moves meetings to the Trash and offers to undo it. One that is being recorded
 * is left out. Rejects if one could not be moved; those before it stay moved.
 */
export async function moveToTrash(meetings: Meeting[]): Promise<void> {
  const moved: Meeting[] = [];
  try {
    for (const meeting of meetings.filter(canDelete)) {
      await api.trashMeeting(meeting.id);
      moved.push(meeting);
    }
  } finally {
    const [first] = moved;
    if (first) {
      const what = moved.length > 1 ? plural(moved.length, "meeting") : `“${first.title}”`;
      notify(`${what} moved to the Trash`, { label: "Undo", run: () => void restore(moved) });
    }
  }
}

/** Puts meetings back where they were, and reports trouble. */
export const restore = (meetings: Pick<Meeting, "id">[]): Promise<unknown> =>
  attempt(async () => {
    for (const { id } of meetings) await api.restoreMeeting(id);
  });
