import { Folder, Mic, SearchX } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { COLUMN, Page } from "@/components/page";
import { PageTools } from "@/components/page-tools";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { AskBar } from "@/features/assistant/ask-bar";
import { FolderHeading } from "@/features/folders/folder-heading";
import { ImportGroup } from "@/features/import/import-group";
import { SummariseAll } from "@/features/summary/summarise-all";
import { useDebounced } from "@/hooks/use-debounced";
import { useFolder } from "@/stores/folders";
import { useImports } from "@/stores/imports";
import { useTranscriptService } from "@/stores/online";
import { newestFirst } from "./by-day";
import { FilterBar } from "./filter-bar";
import { FilterChips } from "./filter-menu";
import { isFiltered, useFilters } from "./filters";
import { MeetingList } from "./meeting-list";
import { OverviewPanel } from "./overview-panel";
import { StartButtons } from "./start-buttons";
import { useMeetings } from "./use-meetings";
import { usePreview, useRoomForPreview } from "./use-preview";
import { useReturnToRow } from "./use-return-to-row";

/** Long enough that crossing the list does not flicker through every meeting. */
const POINT_MS = 120;

export function MeetingsScreen() {
  const { data, error, reload } = useMeetings();
  const { folderId, text, show } = useFilters();
  const folder = useFolder(folderId);
  const service = useTranscriptService();
  const [pointed, setPointed] = useState<string | null>(null);
  const settled = useDebounced(pointed, POINT_MS);

  const files = useImports((s) => s.files);
  const found = newestFirst(data?.items ?? []);
  // A file on its way is shown above. A search or a folder shows all it finds.
  const items = data?.everything
    ? found.filter(({ meeting }) => !files.some((f) => f.state === "added" && f.meeting?.id === meeting.id))
    : found;
  const empty = data?.everything === true && found.length === 0 && files.length === 0;
  useReturnToRow(items.length > 0);
  const shown = items.find((item) => item.meeting.id === settled) ?? items[0];
  const preview = usePreview((s) => !s.hidden);
  const room = useRoomForPreview();
  const previewId = preview && room ? (shown?.meeting.id ?? null) : null;

  const list =
    items.length > 0 ? (
      <MeetingList
        // What is selected in one folder is not selected in another.
        key={folderId}
        items={items}
        query={text}
        previewId={previewId}
        onPoint={setPointed}
      />
    ) : (
      data && !(data.everything && files.length > 0) && <NothingHere />
    );

  if (empty) {
    return (
      <div className="@container flex h-full">
        <div className="min-w-0 flex-1">
          <Page title="Meetings">
            <EmptyState icon={Mic} title="Record your first meeting" actions={<StartButtons named />}>
              You get a written transcript, {service ? `written by ${service} and` : "made and"} kept on this Mac.
            </EmptyState>
          </Page>
        </div>
      </div>
    );
  }

  return (
    <div className="@container/meetings flex h-full">
      <div className="min-w-0 flex-1">
        <Page
          title={folder ? <FolderHeading key={folder.id} folder={folder} onLeave={() => show(null)} /> : "Meetings"}
          footer={<AskBar column={COLUMN} />}
          actions={<FilterBar />}
        >
          <PageTools>
            <StartButtons />
          </PageTools>
          {error && (
            <ErrorNote
              error={error}
              className="mb-4"
              action={<Button size="sm" onClick={reload}>Try again</Button>}
            />
          )}
          <ImportGroup />
          <FilterChips />
          {data?.everything && <SummariseAll />}
          {list}
        </Page>
      </div>
      {preview && room && <OverviewPanel meeting={shown?.meeting} />}
    </div>
  );
}

function NothingHere() {
  const filtered = useFilters(isFiltered);
  const clear = useFilters((s) => s.clear);
  if (!filtered) {
    return (
      <EmptyState icon={Folder} title="This folder is empty">
        Right-click any meeting and choose Move to folder.
      </EmptyState>
    );
  }
  return (
    <EmptyState
      icon={SearchX}
      title="No meetings match"
      actions={<Button onClick={clear}>Show all meetings</Button>}
    >
      Try another word, or show every meeting again.
    </EmptyState>
  );
}
