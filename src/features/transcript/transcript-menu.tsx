import { Ellipsis, Pencil, RotateCw, Trash2 } from "lucide-react";
import { useState } from "react";
import { DeleteMeeting } from "@/components/delete-meeting";
import { NameDialog } from "@/components/name-dialog";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { canDelete, isOpen } from "@/lib/labels";
import { api } from "@/services/api";
import { useMeetingJob } from "@/stores/jobs";
import { go } from "@/stores/nav";
import type { Meeting } from "@/types";

type Asking = "again" | "rename" | "delete" | null;

const HAS_TRANSCRIPT = ["ready", "needs_review", "completed"];

export function TranscriptMenu({ meeting }: { meeting: Meeting }) {
  const [asking, setAsking] = useState<Asking>(null);
  const job = useMeetingJob(meeting.id);
  const close = () => setAsking(null);
  const canRepeat =
    meeting.audioState === "available" &&
    HAS_TRANSCRIPT.includes(meeting.status) &&
    !(job && isOpen(job));
  return (
    <>
      <Menu
        trigger={
          <Button variant="ghost" aria-label="More actions" className="size-8 px-0">
            <Ellipsis />
          </Button>
        }
      >
        {canRepeat && (
          <MenuItem onSelect={() => setAsking("again")}>
            <RotateCw /> Transcribe again…
          </MenuItem>
        )}
        <MenuItem onSelect={() => setAsking("rename")}>
          <Pencil /> Rename…
        </MenuItem>
        <MenuSeparator />
        <MenuItem danger disabled={!canDelete(meeting)} onSelect={() => setAsking("delete")}>
          <Trash2 /> Delete…
        </MenuItem>
      </Menu>
      {asking === "again" && (
        <Confirm
          title="Transcribe this meeting again?"
          confirmLabel="Transcribe Again"
          tone="primary"
          onConfirm={() => api.transcribeAgain(meeting.id)}
          onClose={close}
        >
          <p>
            The new transcript uses the models you have chosen now. This one, with your edits and
            speaker names, stays in Version history.
          </p>
        </Confirm>
      )}
      {asking === "rename" && (
        <NameDialog
          title="Rename meeting"
          label="Title"
          initial={meeting.title}
          submitLabel="Rename"
          onSubmit={(title) => api.renameMeeting(meeting.id, title)}
          onClose={close}
        />
      )}
      {asking === "delete" && (
        <DeleteMeeting meeting={meeting} onDeleted={() => go({ name: "meetings" })} onClose={close} />
      )}
    </>
  );
}
