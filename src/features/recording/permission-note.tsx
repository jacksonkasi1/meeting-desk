import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { MicPermission } from "@/types";

interface PermissionNoteProps {
  permission: Exclude<MicPermission, "granted">;
  onRequest: () => void;
}

export function PermissionNote({ permission, onRequest }: PermissionNoteProps) {
  const denied = permission === "denied";
  return (
    <Note
      tone="warn"
      action={
        denied ? (
          <Button size="sm" onClick={() => void attempt(api.openMicSettings)}>
            Open System Settings
          </Button>
        ) : (
          <Button size="sm" onClick={onRequest}>
            Allow microphone
          </Button>
        )
      }
    >
      {denied
        ? "Microphone access is off. Turn it on for Meeting Desk to record."
        : "Meeting Desk needs your permission to record."}
    </Note>
  );
}
