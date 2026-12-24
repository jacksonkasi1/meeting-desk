import { notesOnScreen } from "@/features/notes/surface";
import { isDialogOpen } from "@/lib/open-dialog";
import { toAppError } from "@/services/api";
import { type Drag, useImports } from "@/stores/imports";
import { go, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { notify, notifyError, notifyHint } from "@/stores/toasts";
import type { Dragged, Dropped, DroppedItem, DroppedKind } from "@/types";
import { receive } from "./receive";

const forNotes = (kind: DroppedKind) => kind === "picture" || kind === "document" || kind === "link";

/** The meeting a person is in, whichever part of it shows. */
function openMeeting(): string | null {
  const { route } = useNav.getState();
  if (route.name === "transcript") return route.id;
  return route.name === "recording" ? (useRecording.getState().status?.meetingId ?? null) : null;
}

/** The notes at a place in the window, unless something lies over them. */
function notesAt(x: number, y: number) {
  const notes = notesOnScreen();
  return notes?.area.contains(document.elementFromPoint(x, y)) ? notes : null;
}

export function dragOver({ kinds, x, y }: Dragged): Drag {
  const notes = kinds.some(forNotes) ? notesAt(x, y) : null;
  if (!notes) return { kinds, place: openMeeting() ? "meeting" : "window" };
  const { left, top, width, height } = notes.area.getBoundingClientRect();
  return { kinds, place: "notes", area: { left, top, width, height }, line: notes.pointAt(x, y).line };
}

export const onDrag = (dragged: Dragged | null): void =>
  useImports.setState({ drag: dragged && dragOver(dragged) });

function refuse(items: DroppedItem[]): void {
  if (items.length === 0) return;
  notifyError({
    code: "invalid_input",
    message: items.length === 1 ? `“${items[0]?.name}” can't be added.` : `${items.length} files can't be added.`,
    action: "Use sound, video, pictures, PDF, Word, PowerPoint, Excel or text files.",
  });
}

async function addToNotes(meetingId: string, items: DroppedItem[], at: number | null): Promise<void> {
  try {
    const { addDropped } = await import("@/features/notes/editor/attach");
    await addDropped(meetingId, items, at);
  } catch (cause) {
    notifyError(toAppError(cause));
  }
}

/** Sends each thing where it belongs: sound to the meetings, the rest to the notes. */
export function onDrop({ items, x, y }: Dropped): void {
  const wanted = items.filter(({ kind }) => forNotes(kind));
  receive(items.filter(({ kind }) => kind === "audio").map(({ path }) => path));
  refuse(items.filter(({ kind }) => kind === "unsupported"));
  if (wanted.length === 0) return;
  const notes = notesAt(x, y);
  const meetingId = notes?.meetingId ?? openMeeting();
  if (!meetingId) {
    notifyHint("Open a meeting first, then drop it there to add it to its notes.");
    return;
  }
  void addToNotes(meetingId, wanted, notes?.pointAt(x, y).pos ?? null);
  if (notes || notesOnScreen()?.meetingId === meetingId) return;
  // Leaving the page would close the dialog and lose what is in it.
  if (isDialogOpen()) notify("Added to My thoughts");
  else go({ name: "transcript", id: meetingId, part: "notes" });
}
