import {
  ArrowUpRight,
  Folder,
  FolderMinus,
  FolderPlus,
  History,
  Info,
  Pencil,
  RotateCw,
  Sparkles,
  SquareCheck,
  Trash2,
  UsersRound,
} from "lucide-react";
import type { MenuGroups } from "@/components/ui/menu-items";
import { moveMeetings } from "@/features/folders/move-meetings";
import { plural } from "@/lib/format";
import { canDelete } from "@/lib/labels";
import { openAssistantWith } from "@/stores/assistant";
import { useFolders } from "@/stores/folders";
import type { Meeting } from "@/types";

/** What needs more than a command. What is left out is not offered. */
export interface MeetingHandlers {
  open?: () => void;
  details?: () => void;
  rename: () => void;
  select?: () => void;
  editSpeakers?: () => void;
  history?: () => void;
  retry?: () => void;
  transcribeAgain?: () => void;
  newFolder: () => void;
  remove: () => void;
}

/** The menu of a meeting, wherever it opens: "…", a right-click, or in the meeting. */
export function meetingActions(meeting: Meeting, on: MeetingHandlers): MenuGroups {
  return [
    [
      on.open && { id: "open", label: "Open", icon: <ArrowUpRight />, shortcut: "Return", run: on.open },
      on.details && { id: "details", label: "Details", icon: <Info />, run: on.details },
    ],
    [
      { id: "rename", label: "Rename", icon: <Pencil />, shortcut: on.open && "F2", run: on.rename },
      moveTo([meeting], on.newFolder),
      on.open && askAssistant([meeting]),
      on.select && { id: "select", label: "Select", icon: <SquareCheck />, shortcut: "⌘-click", run: on.select },
    ],
    [
      on.editSpeakers && { id: "speakers", label: "Edit speakers", icon: <UsersRound />, run: on.editSpeakers },
      on.history && { id: "history", label: "Version history", icon: <History />, run: on.history },
      on.retry && { id: "retry", label: "Try transcribing again", icon: <RotateCw />, run: on.retry },
      on.transcribeAgain && {
        id: "again",
        label: "Transcribe again…",
        icon: <RotateCw />,
        run: on.transcribeAgain,
      },
    ],
    [
      {
        id: "delete",
        label: "Delete…",
        icon: <Trash2 />,
        shortcut: on.open && "Delete",
        danger: true,
        disabled: !canDelete(meeting),
        run: on.remove,
      },
    ],
  ];
}

/** The same for several meetings at once. */
export function severalActions(
  meetings: Meeting[],
  on: Pick<MeetingHandlers, "newFolder" | "remove">,
): MenuGroups {
  return [
    [moveTo(meetings, on.newFolder), askAssistant(meetings)],
    [
      {
        id: "delete",
        label: `Delete ${plural(meetings.length, "meeting")}…`,
        icon: <Trash2 />,
        shortcut: "Delete",
        danger: true,
        disabled: !meetings.some(canDelete),
        run: on.remove,
      },
    ],
  ];
}

const askAssistant = (meetings: Meeting[]) => ({
  id: "ask",
  label: "Ask Assistant",
  icon: <Sparkles />,
  run: () => openAssistantWith(meetings.map((m) => m.id)),
});

function moveTo(meetings: Meeting[], newFolder: () => void) {
  const folders = useFolders.getState().folders ?? [];
  const inAll = (id: string) => meetings.every((m) => m.folderId === id);
  return {
    id: "move",
    label: "Move to folder",
    icon: <Folder />,
    more: [
      folders.map(({ id, name }) => ({
        id,
        label: name,
        icon: <Folder />,
        disabled: inAll(id),
        run: () => void moveMeetings(meetings, id),
      })),
      [
        meetings.some((m) => m.folderId) && {
          id: "out",
          label: "Remove from folder",
          icon: <FolderMinus />,
          run: () => void moveMeetings(meetings, null),
        },
        { id: "new", label: "New folder…", icon: <FolderPlus />, run: newFolder },
      ],
    ],
  };
}
