import { Filter } from "lucide-react";
import { useEffect, useEffectEvent, useMemo, useRef, useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { NameDialog } from "@/components/name-dialog";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { TabList, TabPanel } from "@/components/ui/tabs";
import { SummaryPanel } from "@/features/summary/summary-panel";
import type { Resource } from "@/hooks/use-resource";
import { useSearchRequest } from "@/hooks/use-search-request";
import { notesText } from "@/lib/note-blocks";
import { api } from "@/services/api";
import { useNotesStore } from "@/stores/notes";
import type { MeetingSummary, Segment, Transcript } from "@/types";
import { Banners, JobBanner } from "./banners";
import { EditSpeakers } from "./edit-speakers";
import { notesTools, summaryTools, transcriptTools } from "./header-tools";
import type { SegmentHandlers } from "./segment-actions";
import { SegmentList } from "./segment-list";
import { SpeakerStrip } from "./speaker-strip";
import { ToCheck } from "./to-check";
import { TranscriptHeader } from "./transcript-header";
import { useEdits } from "./use-edits";
import { usePassage } from "./use-passage";
import { usePlayback } from "./use-playback";
import { useSearch } from "./use-search";
import { useSegments } from "./use-segments";
import { useUndoKey } from "./use-undo-key";
import { type MeetingView, VIEWS } from "./use-view";
import type { SegmentListHandle } from "./use-virtual-rows";
import { VersionHistory } from "./version-history";

interface TranscriptViewProps {
  transcript: Transcript;
  summary: Resource<MeetingSummary>;
  view: MeetingView;
  onView: (view: MeetingView) => void;
  onEdited: (transcript: Transcript) => void;
}

/** The header, summary and transcript, inside the tabs of the meeting. */
export function TranscriptView({ transcript, summary, view, onView, onEdited }: TranscriptViewProps) {
  const { meeting, speakers, canUndo } = transcript;
  const list = useRef<SegmentListHandle>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const [editingSpeakers, setEditingSpeakers] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [namingFor, setNamingFor] = useState<Segment | null>(null);

  const filter = useSegments(transcript);
  const { visible, flaggedOnly, flaggedCount } = filter;
  const passage = usePassage(visible, list);
  const { setActiveId, setEditingId, finishEditing } = passage;
  const search = useSearch(visible);
  // Searching always happens in the transcript.
  const find = () => {
    onView("transcript");
    search.show();
  };
  if (view !== "transcript" && search.open) search.close();
  const searching = { search, onSearch: find };
  const notes = useNotesStore((s) => notesText(s.drafts[meeting.id]?.blocks ?? []));
  const edits = useEdits(meeting.id, onEdited);
  const { playingId, toggle } = usePlayback();
  const audible = meeting.audioState === "available";

  const undo = () => void edits.undo();
  useUndoKey(undo, canUndo && view === "transcript");
  useSearchRequest(() => {
    find();
    searchInput.current?.focus();
    searchInput.current?.select();
  });

  // Follow the current match, but not when an edit merely refreshes the list.
  const reveal = useEffectEvent(() => search.match && list.current?.reveal(search.match.index));
  const matchKey = search.match && `${search.match.segmentId}:${search.match.nth}:${search.query}`;
  useEffect(() => {
    if (matchKey) reveal();
  }, [matchKey]);

  const handlers = useMemo<SegmentHandlers>(
    () => ({
      edit: (segment) => {
        setActiveId(segment.id);
        setEditingId(segment.id);
      },
      assign: (segment, speakerId) => void edits.speaker(segment.id, speakerId),
      assignNew: setNamingFor,
      copy: (segment) => void edits.copy(segment.text),
      flag: (segment) => void edits.flag(segment),
      play: audible ? toggle : null,
    }),
    [edits, audible, toggle, setActiveId, setEditingId],
  );

  const tools = {
    summary: () => summaryTools(meeting.title, summary.data?.summary ?? null, searching),
    notes: () => notesTools(notes, searching),
    transcript: () =>
      transcriptTools(transcript, {
        ...searching,
        onUndo: undo,
        onHistory: () => setHistoryOpen(true),
        onEditSpeakers: () => setEditingSpeakers(true),
      }),
  }[view]();

  return (
    <>
      <div className="gutter shrink-0 overflow-hidden">
        <div className={COLUMN}>
          <TranscriptHeader
            meeting={meeting}
            tools={tools}
            searchRef={searchInput}
            aside={view === "transcript" && <ToCheck filter={filter} onStep={passage.stepFlagged} />}
          />
          <TabList label="Meeting" tabs={VIEWS} />
        </div>
      </div>
      <TabPanel value="summary" className="gutter min-h-0 flex-1 overflow-y-auto outline-none">
        <div className={`${COLUMN} pt-6`}>
          <JobBanner meeting={meeting} />
          <SummaryPanel meetingId={meeting.id} resource={summary} />
        </div>
      </TabPanel>
      {/* Stays in the page, so that coming back finds the same place. */}
      <TabPanel
        value="transcript"
        forceMount
        hidden={view !== "transcript"}
        className="flex min-h-0 flex-1 flex-col outline-none"
      >
        <div className="gutter shrink-0 overflow-hidden">
          <div className={`${COLUMN} pt-3 pb-2`}>
            <Banners meeting={meeting} />
            <SpeakerStrip speakers={speakers} filter={filter} />
          </div>
        </div>
        {visible.length === 0 ? (
          <EmptyState
            icon={Filter}
            title={flaggedOnly && flaggedCount === 0 ? "Nothing left to check" : "No passages match"}
            actions={<Button onClick={filter.reset}>Show all</Button>}
          />
        ) : (
          <SegmentList
            ref={list}
            segments={visible}
            starts={filter.starts}
            speakers={speakers}
            handlers={handlers}
            search={search}
            showReasons={flaggedOnly}
            activeId={passage.activeId}
            editingId={passage.editingId}
            playingId={playingId}
            onActive={setActiveId}
            onSave={(id, text) => {
              void edits.text(id, text);
              finishEditing(id);
            }}
            onCancel={finishEditing}
          />
        )}
      </TabPanel>
      <EditSpeakers
        speakers={speakers}
        open={editingSpeakers}
        onOpenChange={setEditingSpeakers}
        onEdited={onEdited}
      />
      <VersionHistory
        transcript={transcript}
        open={historyOpen}
        onOpenChange={setHistoryOpen}
        onRestored={onEdited}
      />
      {namingFor && (
        <NameDialog
          title="New speaker"
          label="Name"
          submitLabel="Add Speaker"
          onSubmit={async (name) => onEdited(await api.reassignToNewSpeaker(namingFor.id, name))}
          onClose={() => setNamingFor(null)}
        />
      )}
    </>
  );
}
