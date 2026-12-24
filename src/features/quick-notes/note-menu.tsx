import { AudioLines, CirclePlus, CircleMinus, Trash2 } from "lucide-react";
import type { MenuGroups } from "@/components/ui/menu-items";
import { quickNotes } from "@/services/quick-notes";
import { goToMeeting } from "@/stores/nav";
import { deleteNote } from "@/stores/quick-notes";
import { attempt } from "@/stores/toasts";
import type { QuickNoteInfo } from "@/types";

/** The same for a row of the list and for a tab. */
export const noteMenu = ({ id, meetingId }: QuickNoteInfo, onAttach: (id: string) => void): MenuGroups => [
  [
    {
      id: "attach",
      label: meetingId ? "Move to another meeting…" : "Add to a meeting…",
      icon: <CirclePlus />,
      run: () => onAttach(id),
    },
    meetingId !== null && {
      id: "open-meeting",
      label: "Open the meeting",
      icon: <AudioLines />,
      run: () => goToMeeting(meetingId),
    },
    meetingId !== null && {
      id: "detach",
      label: "Remove from the meeting",
      icon: <CircleMinus />,
      run: () => void attempt(() => quickNotes.attach(id, null)),
    },
  ],
  [{ id: "delete", label: "Delete", icon: <Trash2 />, danger: true, run: () => void deleteNote(id) }],
];
