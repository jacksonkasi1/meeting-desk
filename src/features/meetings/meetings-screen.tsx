import { FileUp, Folder, Mic, SearchX } from "lucide-react";
import { Tabs as Radix } from "radix-ui";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { FolderHeading } from "@/features/folders/folder-heading";
import { FolderList } from "@/features/folders/folder-list";
import { useDebounced } from "@/hooks/use-debounced";
import { useFolder } from "@/stores/folders";
import { startRecording, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { FilterBar } from "./filter-bar";
import { isFiltered, type MeetingsTab, useFilters } from "./filters";
import { MeetingGroups } from "./meeting-groups";
import { OverviewPanel } from "./overview-panel";
import { useMeetings } from "./use-meetings";

/** Long enough that crossing the list does not flicker through every meeting. */
const POINT_MS = 120;

export function MeetingsScreen() {
  const { data, error, reload } = useMeetings();
  const { tab, folderId, text, show } = useFilters();
  const folder = useFolder(folderId);
  const choosing = tab === "folders" && folderId === null;
  const [pointed, setPointed] = useState<string | null>(null);
  const settled = useDebounced(pointed, POINT_MS);

  const items = data?.items ?? [];
  const empty = data?.everything === true && items.length === 0;
  const shown = items.find((item) => item.meeting.id === settled) ?? items[0];
  const selectedId = choosing ? null : (shown?.meeting.id ?? null);

  const list =
    items.length > 0 ? (
      <MeetingGroups
        items={items}
        query={text}
        selectedId={selectedId}
        onPoint={setPointed}
      />
    ) : (
      data && <NothingHere />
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
            <EmptyState icon={Mic} title="Record your first meeting" actions={<Actions />}>
              You get a written transcript that never leaves this Mac.
            </EmptyState>
          </Page>
        </div>
      </div>
    );
  }

  return (
    <div className="@container flex h-full">
      <Radix.Root
        value={tab}
        onValueChange={(next) => show(next as MeetingsTab)}
        className="min-w-0 flex-1"
      >
        <Page
          title="Meetings"
          actions={<Actions />}
          header={
            <>
              <FilterBar />
              <Radix.List aria-label="Meetings" className="flex gap-5 border-b border-line">
                {(
                  [
                    ["all", "All meetings"],
                    ["folders", "Folders"],
                  ] as const
                ).map(([id, label]) => (
                  <Radix.Trigger
                    key={id}
                    value={id}
                    className="-mb-px h-9 border-b-2 border-transparent text-label font-medium text-muted transition-colors hover:text-ink data-[state=active]:border-ink data-[state=active]:text-ink"
                  >
                    {label}
                  </Radix.Trigger>
                ))}
              </Radix.List>
            </>
          }
        >
          {error && (
            <ErrorNote
              error={error}
              className="mb-4"
              action={<Button size="sm" onClick={reload}>Try again</Button>}
            />
          )}
          <div className="pt-4">
            <Radix.Content value="all" className="outline-none">
              {list}
            </Radix.Content>
            <Radix.Content value="folders" className="outline-none">
              {foldersContent}
            </Radix.Content>
          </div>
        </Page>
      </Radix.Root>
      <OverviewPanel meeting={choosing ? undefined : shown?.meeting} />
    </div>
  );
}

function NothingHere() {
  const filtered = useFilters(isFiltered);
  const clear = useFilters((s) => s.clear);
  if (!filtered) {
    return (
      <EmptyState icon={Folder} title="This folder is empty">
        Under All meetings, point at a meeting and choose Add to Folder.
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

function Actions() {
  const open = useNav((s) => s.open);
  const recording = useRecording((s) => s.status !== null);
  return (
    <>
      <Button size="sm" onClick={() => open("import")}>
        <FileUp /> Import Audio
      </Button>
      <Button size="sm" variant="primary" onClick={startRecording}>
        <Mic /> {recording ? "Go to Recording" : "Start Recording"}
      </Button>
    </>
  );
}
