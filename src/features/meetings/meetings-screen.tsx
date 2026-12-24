import { Folder, Mic, SearchX } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { COLUMN, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { TabList, TabPanel, TabsRoot } from "@/components/ui/tabs";
import { AskBar } from "@/features/assistant/ask-bar";
import { FolderHeading } from "@/features/folders/folder-heading";
import { FolderList } from "@/features/folders/folder-list";
import { ImportGroup } from "@/features/import/import-group";
import { SummariseAll } from "@/features/summary/summarise-all";
import { useDebounced } from "@/hooks/use-debounced";
import { useFolder } from "@/stores/folders";
import { useImports } from "@/stores/imports";
import { newestFirst } from "./by-day";
import { FilterBar } from "./filter-bar";
import { FilterChips } from "./filter-menu";
import { isFiltered, type MeetingsTab, useFilters } from "./filters";
import { MeetingList } from "./meeting-list";
import { OverviewPanel } from "./overview-panel";
import { StartButtons } from "./start-buttons";
import { useMeetings } from "./use-meetings";
import { usePreview, useRoomForPreview } from "./use-preview";
import { useReturnToRow } from "./use-return-to-row";

/** Long enough that crossing the list does not flicker through every meeting. */
const POINT_MS = 120;

const TABS: { id: MeetingsTab; label: string }[] = [
  { id: "all", label: "All meetings" },
  { id: "folders", label: "Folders" },
];

export function MeetingsScreen() {
  const { data, error, reload } = useMeetings();
  const { tab, folderId, text, show } = useFilters();
  const folder = useFolder(folderId);
  const choosing = tab === "folders" && folderId === null;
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
        key={`${tab}:${folderId}`}
        items={items}
        query={text}
        previewId={previewId}
        onPoint={setPointed}
      />
    ) : (
      data && !(data.everything && files.length > 0) && <NothingHere />
    );

  const foldersContent = folder ? (
    <>
      <FolderHeading folder={folder} onLeave={() => show("folders")} />
      {list}
    </>
  ) : (
    <FolderList onOpen={(id) => show("folders", id)} />
  );

  if (empty) {
    return (
      <div className="@container flex h-full">
        <div className="min-w-0 flex-1">
          <Page title="Meetings">
            <EmptyState icon={Mic} title="Record your first meeting" actions={<StartButtons named />}>
              You get a written transcript that never leaves this Mac.
            </EmptyState>
          </Page>
        </div>
      </div>
    );
  }

  return (
    <div className="@container/meetings flex h-full">
      <TabsRoot
        value={tab}
        onValueChange={(next) => show(next as MeetingsTab)}
        className="min-w-0 flex-1"
      >
        <Page
          title="Meetings"
          footer={<AskBar suggestion="What is still open?" placeholder="Ask anything about your meetings…" column={COLUMN} />}
          actions={<StartButtons />}
          header={
            <div className="flex items-end gap-4 border-b border-line">
              <TabList label="Meetings" tabs={TABS} className="shrink-0 border-none" />
              <FilterBar />
            </div>
          }
        >
          {error && (
            <ErrorNote
              error={error}
              className="mb-4"
              action={<Button size="sm" onClick={reload}>Try again</Button>}
            />
          )}
          <ImportGroup />
          <FilterChips />
          <TabPanel value="all" className="outline-none">
            {data?.everything && <SummariseAll />}
            {list}
          </TabPanel>
          <TabPanel value="folders" className="outline-none">
            {foldersContent}
          </TabPanel>
        </Page>
      </TabsRoot>
      {preview && room && !choosing && <OverviewPanel meeting={shown?.meeting} />}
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
