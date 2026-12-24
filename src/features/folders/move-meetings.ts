import { plural } from "@/lib/format";
import { api } from "@/services/api";
import { useFolders } from "@/stores/folders";
import { attempt, notify } from "@/stores/toasts";
import type { Meeting } from "@/types";

type Movable = Pick<Meeting, "id" | "folderId">;

/** Puts meetings in a folder, or in none. Several at once can be moved back. */
export async function moveMeetings(meetings: Movable[], to: string | null): Promise<boolean> {
  const moving = meetings.filter((m) => m.folderId !== to);
  const moved = await attempt(async () => {
    for (const { id } of moving) await api.setMeetingFolder(id, to);
    return true;
  });
  if (!moved) return false;
  if (moving.length > 1) {
    const name = useFolders.getState().folders?.find((f) => f.id === to)?.name;
    notify(`${plural(moving.length, "meeting")} moved${name ? ` to ${name}` : " out of the folder"}`, {
      label: "Undo",
      run: () =>
        void attempt(async () => {
          for (const { id, folderId } of moving) await api.setMeetingFolder(id, folderId);
        }),
    });
  }
  return true;
}
