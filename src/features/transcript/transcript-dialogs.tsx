import { NameDialog } from "@/components/name-dialog";
import { api } from "@/services/api";
import type { Segment, Transcript } from "@/types";
import { EditSpeakers } from "./edit-speakers";
import { VersionHistory } from "./version-history";

/** What can be open over a transcript: one of these, or a new speaker for a passage. */
export type TranscriptDialog = "speakers" | "history" | { speakerFor: Segment } | null;

interface TranscriptDialogsProps {
  transcript: Transcript;
  open: TranscriptDialog;
  onOpen: (dialog: TranscriptDialog) => void;
  onEdited: (transcript: Transcript) => void;
}

export function TranscriptDialogs({ transcript, open, onOpen, onEdited }: TranscriptDialogsProps) {
  const close = () => onOpen(null);
  const passage = open && typeof open === "object" ? open.speakerFor : null;
  return (
    <>
      <EditSpeakers
        speakers={transcript.speakers}
        open={open === "speakers"}
        onOpenChange={(shown) => !shown && close()}
        onEdited={onEdited}
      />
      <VersionHistory
        transcript={transcript}
        open={open === "history"}
        onOpenChange={(shown) => !shown && close()}
        onRestored={onEdited}
      />
      {passage && (
        <NameDialog
          title="New speaker"
          label="Name"
          submitLabel="Add Speaker"
          onSubmit={async (name) => onEdited(await api.reassignToNewSpeaker(passage.id, name))}
          onClose={close}
        />
      )}
    </>
  );
}
