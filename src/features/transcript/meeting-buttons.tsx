import { useState } from "react";
import { DeleteMeeting } from "@/components/delete-meeting";
import { Button } from "@/components/ui/button";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";

export function TranscribeButton({ meeting, label }: { meeting: Meeting; label: string }) {
  return (
    <Button variant="primary" onClick={() => void attempt(() => api.transcribeAgain(meeting.id))}>
      {label}
    </Button>
  );
}

export function DeleteButton({ meeting }: { meeting: Meeting }) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <Button onClick={() => setAsking(true)}>Delete Meeting</Button>
      {asking && (
        <DeleteMeeting
          meeting={meeting}
          onDeleted={() => go({ name: "meetings" })}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  );
}
