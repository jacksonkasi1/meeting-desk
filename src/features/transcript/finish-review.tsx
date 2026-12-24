import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { canFinishReview } from "@/lib/labels";
import { api } from "@/services/api";
import { notifyDone } from "@/stores/brief";
import { useSettings } from "@/stores/settings";
import { notify } from "@/stores/toasts";
import type { Meeting, RetentionPolicy } from "@/types";

/** These policies remove the audio as soon as the review is finished. */
const REMOVES: RetentionPolicy[] = ["after_transcription", "after_review"];

const KEPT: Partial<Record<RetentionPolicy, string>> = {
  after_seven_days: "The audio is removed after 7 days, as set in Settings.",
  after_thirty_days: "The audio is removed after 30 days, as set in Settings.",
  keep: "The audio is kept until you delete this meeting.",
};

export function FinishReview({ meeting }: { meeting: Meeting }) {
  const [asking, setAsking] = useState(false);
  if (!canFinishReview(meeting)) return null;
  return (
    <>
      <Button onClick={() => setAsking(true)} className="mx-1">Finish Review</Button>
      {asking && <ConfirmFinish meeting={meeting} onClose={() => setAsking(false)} />}
    </>
  );
}

function ConfirmFinish({ meeting, onClose }: { meeting: Meeting; onClose: () => void }) {
  const retention = useSettings((s) => s.settings?.retention ?? "after_review");
  const removes = REMOVES.includes(retention) && meeting.audioState === "available";
  const finish = async () => {
    const { audioState } = await api.finishReview(meeting.id);
    if (audioState === "disposed" && removes) notify("Review finished and audio removed");
    else if (audioState !== "disposal_failed") notifyDone("Review finished");
  };
  return (
    <Confirm
      title="Finish review?"
      confirmLabel={removes ? "Finish and Remove Audio" : "Finish Review"}
      tone={removes ? "danger" : "primary"}
      onConfirm={finish}
      onClose={onClose}
    >
      {removes ? (
        <p>
          The audio is permanently removed, so it can't be played or transcribed again. You keep the
          transcript and can still edit it.
        </p>
      ) : (
        <p>
          {meeting.audioState === "available" && `${KEPT[retention]} `}
          You can still edit the transcript.
        </p>
      )}
    </Confirm>
  );
}
