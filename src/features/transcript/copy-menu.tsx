import { Copy, FileText, NotebookPen, Sparkles } from "lucide-react";
import { ActionMenu } from "@/components/ui/action-menu";
import { Button } from "@/components/ui/button";
import type { MenuGroups } from "@/components/ui/menu-items";
import { notesText, toBlocks } from "@/lib/note-blocks";
import { api } from "@/services/api";
import { copyText } from "@/services/clipboard";
import { draftOf } from "@/stores/notes";
import { summaryKey } from "@/stores/texts";
import { attempt, notifyHint } from "@/stores/toasts";

/** What is on the screen if it is open, as it may not be saved yet; else what is kept. */
async function written(key: string, kept: () => Promise<{ doc: unknown }>): Promise<string> {
  return notesText(draftOf(key)?.blocks ?? toBlocks((await kept()).doc));
}

const copy = (text: () => Promise<string>, nothing: string) =>
  void attempt(async () => {
    const words = await text();
    if (words.trim()) await copyText(words);
    else notifyHint(nothing);
  });

interface CopyMenuProps {
  meetingId: string;
  /** The words of the meeting, once it has any. */
  transcript?: () => string;
}

/** The three texts of a meeting, ready to paste elsewhere. Nothing leaves this Mac by itself. */
export function CopyMenu({ meetingId, transcript }: CopyMenuProps) {
  const groups = (): MenuGroups => [
    [
      {
        id: "summary",
        label: "Copy Summary",
        icon: <Sparkles />,
        run: () => copy(() => written(summaryKey(meetingId), () => api.getSummaryDocument(meetingId)), "There is no summary yet."),
      },
      {
        id: "notes",
        label: "Copy My Notes",
        icon: <NotebookPen />,
        run: () => copy(() => written(meetingId, () => api.getNotesDocument(meetingId)), "My notes are empty."),
      },
    ],
    [
      {
        id: "transcript",
        label: "Copy Transcript",
        icon: <FileText />,
        disabled: !transcript,
        run: () => transcript && void copyText(transcript()),
      },
    ],
  ];
  return (
    <ActionMenu
      groups={groups}
      trigger={
        <Button variant="ghost" size="sm" aria-label="Copy from this meeting" className="text-ink">
          <Copy /> Copy
        </Button>
      }
    />
  );
}
