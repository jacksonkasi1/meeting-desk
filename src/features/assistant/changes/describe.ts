import {
  FileText,
  FolderPen,
  FolderPlus,
  FolderX,
  Folders,
  type LucideIcon,
  Merge,
  NotebookPen,
  Quote,
  RotateCw,
  Trash2,
  UserPen,
} from "lucide-react";
import { clock, plural } from "@/lib/format";
import type { AppPlace, ProposedChange } from "@/types";
import { PART_NAME } from "../source-place";

type Change = Exclude<ProposedChange, { kind: "open" }>;

interface Description {
  icon: LucideIcon;
  /** What it does, as a heading. */
  title: string;
  /** The meeting it is about. */
  where?: string;
}

export function describe(change: Change): Description {
  switch (change.kind) {
    case "library":
      return { icon: Folders, title: libraryTitle(change.plan.changes) };
    case "createFolder":
      return { icon: FolderPlus, title: "New folder" };
    case "renameFolder":
      return { icon: FolderPen, title: "Rename folder" };
    case "deleteFolder":
      return { icon: FolderX, title: "Remove folder" };
    case "summary":
      return { icon: FileText, title: "Change the summary", where: change.meetingTitle };
    case "notes":
      return { icon: NotebookPen, title: notesTitle(change), where: change.meetingTitle };
    case "speaker":
      return { icon: UserPen, title: "Rename speaker", where: change.meetingTitle };
    case "mergeSpeakers":
      return { icon: Merge, title: "Same person", where: change.meetingTitle };
    case "passage":
      return {
        icon: Quote,
        title: `Correct the transcript at ${clock(change.startMs)}`,
        where: change.meetingTitle,
      };
    case "summarise":
      return { icon: FileText, title: `Summarise ${plural(change.meetings.length, "meeting")}` };
    case "transcribeAgain":
      return { icon: RotateCw, title: "Transcribe again" };
    case "deleteMeeting":
      return { icon: Trash2, title: "Delete meeting" };
  }
}

function libraryTitle(changes: { newTitle: string | null; newFolder: string | null }[]): string {
  const titles = changes.filter((c) => c.newTitle).length;
  const moves = changes.filter((c) => c.newFolder).length;
  if (!moves) return `Rename ${plural(titles, "meeting")}`;
  if (!titles) return `Move ${plural(moves, "meeting")}`;
  return `Rename and move ${plural(changes.length, "meeting")}`;
}

function notesTitle({ before, markdown, spot }: Extract<Change, { kind: "notes" }>): string {
  if (!markdown.trim()) return "Remove from my thoughts";
  if (before.trim() || spot.kind === "replace") return "Change my thoughts";
  return "Add to my thoughts";
}

export function placeLabel(place: AppPlace): string {
  switch (place.kind) {
    case "meeting":
      return place.part
        ? `Open ${place.meeting.title}, ${PART_NAME[place.part]}`
        : `Open ${place.meeting.title}`;
    case "folder":
      return `Open ${place.name}`;
    case "meetings":
      return "Open Meetings";
    case "recording":
      return "Start Recording";
    case "import":
      return "Import Audio";
    case "models":
      return "Open AI Models";
    case "settings":
      return "Open Settings";
  }
}
