import { Ellipsis, Info, Pencil, RotateCw, Trash2 } from "lucide-react";
import { useState } from "react";
import { DeleteMeeting } from "@/components/delete-meeting";
import { NameDialog } from "@/components/name-dialog";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { dateTime } from "@/lib/format";
import { canDelete } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { MeetingListItem } from "@/types";
import { MeetingOverview } from "./meeting-overview";

export function MeetingMenu({ item: { meeting, job } }: { item: MeetingListItem }) {
  const [asking, setAsking] = useState<"details" | "rename" | "delete" | null>(null);
  const close = () => setAsking(null);
  return (
    <>
      <Menu
        trigger={
          <Button
            variant="ghost"
            aria-label={`More actions for ${meeting.title}`}
            // Hidden visually until hover/focus so status labels align flush on the right.
            className="h-7 w-0 overflow-hidden px-0 text-muted opacity-0 pointer-events-none hover:text-ink group-hover:ml-1 group-hover:w-7 group-hover:opacity-100 group-hover:pointer-events-auto group-focus-within:ml-1 group-focus-within:w-7 group-focus-within:opacity-100 group-focus-within:pointer-events-auto aria-expanded:ml-1 aria-expanded:w-7 aria-expanded:opacity-100 aria-expanded:pointer-events-auto"
          >
            <Ellipsis className="size-4" />
          </Button>
        }
      >
        <MenuItem onSelect={() => setAsking("details")}>
          <Info /> Details
        </MenuItem>
        <MenuItem onSelect={() => setAsking("rename")}>
          <Pencil /> Rename…
        </MenuItem>
        {job?.canRetry && (
          <MenuItem onSelect={() => void attempt(() => api.retryJob(job.id))}>
            <RotateCw /> Try transcribing again
          </MenuItem>
        )}
        <MenuSeparator />
        <MenuItem danger disabled={!canDelete(meeting)} onSelect={() => setAsking("delete")}>
          <Trash2 /> Delete…
        </MenuItem>
      </Menu>
      {asking === "details" && (
        <Dialog
          open
          onOpenChange={(open) => !open && close()}
          title={meeting.title}
          description={dateTime(meeting.createdAtMs)}
        >
          <MeetingOverview meeting={meeting} />
        </Dialog>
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
      {asking === "delete" && <DeleteMeeting meeting={meeting} onClose={close} />}
    </>
  );
}
