import type { ReactNode } from "react";
import { Confirm } from "@/components/ui/confirm";
import { plural } from "@/lib/format";
import { useRecording } from "@/stores/recording";
import type { StorageKind, StorageReport } from "@/types";
import { areKept } from "./storage-kinds";

interface Question {
  title: string;
  confirmLabel: string;
  /** What goes, whether it can come back, and what stays. */
  body: ReactNode;
}

function questionOf(kind: StorageKind, report: StorageReport, recording: boolean): Question {
  const { audio, text, trash } = report;
  switch (kind) {
    case "audio":
      return {
        title: `Delete ${plural(audio.meetings, "recording")}?`,
        confirmLabel: audio.meetings === 1 ? "Delete Recording" : "Delete Recordings",
        body: (
          <>
            <p>You can't undo this, and you can't play or transcribe them again afterwards.</p>
            <p>
              Transcripts, summaries and notes stay.{" "}
              {audio.kept > 0 && `${plural(audio.kept, "recording")} ${areKept(audio.kept)}`}
            </p>
          </>
        ),
      };
    case "meetings":
      return {
        title: `Move ${plural(text.meetings, "meeting")} to the Trash?`,
        confirmLabel: "Move to Trash",
        body: (
          <>
            <p>
              Their recordings, transcripts, summaries and notes go with them. You can restore them for
              30 days. After that they are deleted for good.
            </p>
            <p>
              Quick notes stay{recording && ", and so does the meeting being recorded"}. Space is free
              again once the Trash is emptied.
            </p>
          </>
        ),
      };
    case "trash":
      return {
        title: `Delete ${plural(trash.meetings, "meeting")} forever?`,
        confirmLabel: "Empty Trash",
        body: (
          <p>
            Their recordings, transcripts, summaries and notes are deleted from this Mac. You can't undo
            this. Quick notes stay.
          </p>
        ),
      };
    case "index":
      return {
        title: "Delete the search index?",
        confirmLabel: "Delete Index",
        body: (
          <>
            <p>Search by meaning is turned off. The Assistant still finds the words you type.</p>
            <p>Your meetings and notes stay. Turn it on again, and a new index is made.</p>
          </>
        ),
      };
  }
}

interface StorageCleanProps {
  kind: StorageKind;
  /** As it was when the person asked: the figures change while it is cleaned. */
  report: StorageReport;
  onClean: (kind: StorageKind) => Promise<void>;
  onClose: () => void;
}

export function StorageClean({ kind, report, onClean, onClose }: StorageCleanProps) {
  const recording = useRecording((s) => s.status !== null);
  const { title, confirmLabel, body } = questionOf(kind, report, recording);
  return (
    <Confirm title={title} confirmLabel={confirmLabel} onConfirm={() => onClean(kind)} onClose={onClose}>
      {body}
    </Confirm>
  );
}
