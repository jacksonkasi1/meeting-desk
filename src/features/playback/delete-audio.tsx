import { Confirm } from "@/components/ui/confirm";
import { api } from "@/services/api";
import { notifyDone } from "@/stores/brief";
import type { Meeting } from "@/types";

interface DeleteAudioProps {
  meeting: Meeting;
  onClose: () => void;
}

/** Asks before the recording of one meeting is erased, and says what is lost. */
export function DeleteAudio({ meeting, onClose }: DeleteAudioProps) {
  return (
    <Confirm
      title="Delete the audio of this meeting?"
      confirmLabel="Delete Audio"
      onConfirm={async () => {
        await api.deleteMeetingAudio(meeting.id);
        notifyDone("Audio deleted");
      }}
      onClose={onClose}
    >
      <p>You can't undo this, and you can't play or transcribe it again afterwards.</p>
      <p>
        The transcript, summary and notes stay.
        {meeting.origin === "imported" && " The file it was added from is not touched."}
      </p>
    </Confirm>
  );
}
