import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { ACCESS, type Access } from "@/services/access";
import { attempt } from "@/stores/toasts";
import type { MicPermission } from "@/types";

const TEXT: Record<Access, { denied: string; undecided: string; allow: string }> = {
  microphone: {
    denied: "Microphone access is off. Turn it on for Meeting Desk to record.",
    undecided: "Meeting Desk needs your permission to record.",
    allow: "Allow microphone",
  },
  computer: {
    denied:
      "Access to your Mac's sound is off. Turn it on for Meeting Desk to record the other people.",
    undecided: "Meeting Desk needs your permission to record the other people.",
    allow: "Allow computer sound",
  },
  calendar: {
    denied: "Access to your Calendar is off. Turn it on for Meeting Desk to list your events.",
    undecided: "Meeting Desk needs your permission to read your Calendar.",
    allow: "Allow Calendar",
  },
};

export function OpenSystemSettings({ access }: { access: Access }) {
  return (
    <Button size="sm" onClick={() => void attempt(ACCESS[access].openSettings)}>
      Open System Settings
    </Button>
  );
}

interface PermissionNoteProps {
  access: Access;
  permission: Exclude<MicPermission, "granted">;
  onRequest: () => void;
}

export function PermissionNote({ access, permission, onRequest }: PermissionNoteProps) {
  const text = TEXT[access];
  const denied = permission === "denied";
  return (
    <Note
      tone="warn"
      action={
        denied ? (
          <OpenSystemSettings access={access} />
        ) : (
          <Button size="sm" onClick={onRequest}>
            {text.allow}
          </Button>
        )
      }
    >
      {denied ? text.denied : text.undecided}
    </Note>
  );
}
