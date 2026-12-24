import { Trash2 } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import type { TrashedMeeting } from "@/types";
import { DeleteForever } from "./delete-forever";
import { TrashRow } from "./trash-row";

/** Meetings that were deleted, until they are gone for good. */
export function TrashScreen() {
  const { data, error, reload } = useResource(api.listTrash, "meetings-changed");
  // As they were when the question was asked: it names how many there are.
  const [asking, setAsking] = useState<{ items: TrashedMeeting[]; all: boolean } | null>(null);
  const items = data ?? [];
  return (
    <Page
      title="Trash"
      actions={
        items.length > 0 && <Button onClick={() => setAsking({ items, all: true })}>Empty Trash…</Button>
      }
    >
      {error && (
        <ErrorNote
          error={error}
          className="mb-4"
          action={<Button size="sm" onClick={reload}>Try again</Button>}
        />
      )}
      {items.length > 0 && (
        <>
          <p className="mb-4 text-label text-muted">
            Meetings stay here for 30 days. Then they are deleted for good.
          </p>
          <ul aria-label="Deleted meetings" className="-mx-2.5 space-y-0.5">
            {items.map((item) => (
              <TrashRow
                key={item.meeting.id}
                item={item}
                onDelete={() => setAsking({ items: [item], all: false })}
              />
            ))}
          </ul>
        </>
      )}
      {data && items.length === 0 && (
        <EmptyState icon={Trash2} title="The Trash is empty">
          A meeting you delete stays here for 30 days, so you can restore it.
        </EmptyState>
      )}
      {asking && <DeleteForever {...asking} onClose={() => setAsking(null)} />}
    </Page>
  );
}
