import { FileUp, Folder, Mic, SearchX } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useDebounced } from "@/hooks/use-debounced";
import { useNav, startRecording } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { FilterBar } from "./filter-bar";
import { isFiltered, useFilters } from "./filters";
import { MeetingGroups } from "./meeting-groups";
import { MeetingTabs } from "./meeting-tabs";
import { OverviewPanel } from "./overview-panel";
import { useMeetings } from "./use-meetings";

/** Long enough that crossing the list does not flicker through every meeting. */
const POINT_MS = 150;

export function MeetingsScreen() {
  const { data, error, reload } = useMeetings();
  const text = useFilters((s) => s.text);
  const choosing = useFilters((s) => s.tab === "folders" && s.folderId === null);
  const [pointed, setPointed] = useState<string | null>(null);
  const settled = useDebounced(pointed, POINT_MS);

  const items = data?.items ?? [];
  const empty = data?.everything === true && items.length === 0;
  const shown = items.find((item) => item.meeting.id === settled) ?? items[0];
  const list =
    items.length > 0 ? (
      <MeetingGroups items={items} query={text} onPoint={setPointed} />
    ) : (
      data && <NothingHere />
    );

  return (
    <div className="@container flex h-full">
      <div className="min-w-0 flex-1">
        <Page title="Meetings" actions={empty ? undefined : <Actions />}>
          {error && (
            <ErrorNote
              error={error}
              className="mb-4"
              action={<Button size="sm" onClick={reload}>Try again</Button>}
            />
          )}
          {empty ? (
            <EmptyState icon={Mic} title="Record your first meeting" actions={<Actions />}>
              You get a written transcript that never leaves this Mac.
            </EmptyState>
          ) : (
            <>
              <FilterBar />
              <MeetingTabs list={list} />
            </>
          )}
        </Page>
      </div>
      {!empty && <OverviewPanel meeting={choosing ? undefined : shown?.meeting} />}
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
      <Button onClick={() => open("import")}>
        <FileUp /> Import Audio
      </Button>
      <Button variant="primary" onClick={startRecording}>
        <Mic /> {recording ? "Go to Recording" : "Start Recording"}
      </Button>
    </>
  );
}
