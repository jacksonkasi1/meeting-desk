import { Ellipsis } from "lucide-react";
import { useState } from "react";
import { ActionMenu } from "@/components/ui/action-menu";
import { IconButton } from "@/components/ui/icon-button";
import { NewFolder } from "@/features/folders/new-folder";
import { meetingActions } from "@/features/meetings/meeting-actions";
import type { Meeting } from "@/types";

interface RecordingMenuProps {
  meetingId: string;
  title: string;
  folderId: string | null;
  onRename: () => void;
}

/** The "…" menu while a recording runs, reusing the meeting action definitions. */
export function RecordingMenu({ meetingId, title, folderId, onRename }: RecordingMenuProps) {
  const [makingFolder, setMakingFolder] = useState(false);
  const stub: Meeting = {
    id: meetingId,
    title,
    origin: "recorded",
    sourceName: null,
    createdAtMs: 0,
    durationMs: 0,
    status: "recording",
    audioState: "available",
    language: null,
    expectedSpeakers: null,
    speakerCount: 0,
    trackCount: 1,
    speechModel: null,
    speakerModel: null,
    folderId,
  };
  const groups = () =>
    meetingActions(stub, {
      rename: onRename,
      newFolder: () => setMakingFolder(true),
      remove: () => undefined,
    });
  return (
    <>
      <ActionMenu
        groups={groups}
        trigger={
          <IconButton label="More actions">
            <Ellipsis />
          </IconButton>
        }
      />
      {makingFolder && (
        <NewFolder meetings={[{ id: meetingId, folderId }]} onClose={() => setMakingFolder(false)} />
      )}
    </>
  );
}
