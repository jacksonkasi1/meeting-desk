import { Check, Undo2, X } from "lucide-react";
import { useState } from "react";
import { DeleteMeeting } from "@/components/delete-meeting";
import { Button } from "@/components/ui/button";
import { api } from "@/services/api";
import { replaceChange } from "@/stores/assistant-talk";
import { useLibrary } from "@/stores/library";
import { go, useNav } from "@/stores/nav";
import type { AssistantChange, ChangeState } from "@/types";
import { type ChangeWork, isEmpty } from "./use-changes";

interface ChangeButtonsProps {
  messageId: string;
  change: AssistantChange;
  work: ChangeWork;
}

const DECIDED: Record<Exclude<ChangeState, "proposed">, { icon: typeof Check; text: string }> = {
  applied: { icon: Check, text: "Applied" },
  rejected: { icon: X, text: "Rejected" },
  undone: { icon: Undo2, text: "Undone" },
};

/** Apply or reject; afterwards what was decided, and Undo. */
export function ChangeButtons({ messageId, change, work }: ChangeButtonsProps) {
  const { state, canUndo, what } = change;
  const { busy } = work;
  if (state !== "proposed") {
    const { icon: Icon, text } = DECIDED[state];
    return (
      <p role="status" className="mt-2 flex h-6 items-center gap-1.5 text-caption text-muted">
        <Icon aria-hidden className="size-3.5" />
        {text}
        {state === "applied" && canUndo && (
          <>
            <span aria-hidden>·</span>
            <Button variant="link" className="text-caption" disabled={busy} onClick={() => void work.undo()}>
              Undo
            </Button>
          </>
        )}
      </p>
    );
  }
  return (
    <div className="mt-3 flex items-center gap-1">
      {what.kind === "deleteMeeting" ? (
        <DeleteButton messageId={messageId} change={change} meetingId={what.meeting.meetingId} />
      ) : (
        <Button
          size="sm"
          disabled={busy || isEmpty(change, work.skip)}
          onClick={() => void work.apply()}
        >
          {busy ? "Applying…" : "Apply"}
        </Button>
      )}
      <Button
        size="sm"
        variant="ghost"
       
        disabled={busy}
        onClick={() => void work.reject()}
      >
        Reject
      </Button>
    </div>
  );
}

interface DeleteButtonProps {
  messageId: string;
  change: AssistantChange;
  meetingId: string;
}

/** The usual question comes first, and the meeting goes to the Trash. */
function DeleteButton({ messageId, change, meetingId }: DeleteButtonProps) {
  const [asking, setAsking] = useState(false);
  const meeting = useLibrary((s) => s.meetings?.find(({ id }) => id === meetingId));
  const onDeleted = () => {
    replaceChange(messageId, { ...change, state: "applied", canUndo: false });
    // The conversation hides what was about a deleted meeting, maybe this change with it.
    void api.settleAssistantChange(messageId, change.id, "applied").catch(() => undefined);
    const { route } = useNav.getState();
    if (route.name === "transcript" && route.id === meetingId) go({ name: "meetings" });
  };
  return (
    <>
      <Button size="sm" disabled={!meeting} onClick={() => setAsking(true)}>
        Delete…
      </Button>
      {asking && meeting && (
        <DeleteMeeting meeting={meeting} onDeleted={onDeleted} onClose={() => setAsking(false)} />
      )}
    </>
  );
}
