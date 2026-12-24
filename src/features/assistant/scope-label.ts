import type { Folder, Meeting, AssistantScope } from "@/types";
import type { Look } from "@/stores/assistant-state";

interface Names {
  seen: Look | null;
  /** The meeting in view is the page beside the panel. */
  beside: boolean;
  meetings: Meeting[] | null;
  folders: Folder[] | null;
}

/** Which meetings a question reaches, in a few words. */
export function scopeLabel(scope: AssistantScope, { seen, beside, meetings, folders }: Names): string {
  if (scope.kind === "all") return "All meetings";
  if (scope.kind === "folder") {
    const folder = folders?.find(({ id }) => id === scope.id);
    return folder ? `Folder: ${folder.name}` : "A folder";
  }
  const [id] = scope.ids;
  if (scope.ids.length !== 1) return `${scope.ids.length} meetings`;
  const inView = seen?.focus.meetingId === id;
  if (inView && beside) return "This meeting";
  return (inView && seen?.title) || meetings?.find((m) => m.id === id)?.title || "One meeting";
}
