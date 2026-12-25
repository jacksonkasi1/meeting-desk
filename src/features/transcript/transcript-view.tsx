import { type RefObject, useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from "react";
import { READING } from "@/components/page";
import { TabPanel } from "@/components/ui/tabs";
import { seek, togglePassage, usePlayer } from "@/features/playback/player";
import { useHeardPassage } from "@/features/playback/use-heard-passage";
import { useMeetingPlayer } from "@/features/playback/use-meeting-player";
import { SummaryPanel } from "@/features/summary/summary-panel";
import type { Resource } from "@/hooks/use-resource";
import { useSearchRequest } from "@/hooks/use-search-request";
import type { MeetingSummary, Transcript } from "@/types";
import { JobBanner } from "./banners";
import { formatTranscript } from "./format-transcript";
import { transcriptTools } from "./header-tools";
import type { SegmentHandlers } from "./segment-menu";
import { peopleOf } from "./people";
import type { TalkPlace } from "./talk-place";
import { ToCheck } from "./to-check";
import { type TranscriptDialog, TranscriptDialogs } from "./transcript-dialogs";
import { TranscriptHeader } from "./transcript-header";
import { TranscriptPanel } from "./transcript-panel";
import { useEdits } from "./use-edits";
import { usePassage } from "./use-passage";
import { useReturnToPlace } from "./use-return-to-place";
import { useSearch } from "./use-search";
import { useSegments } from "./use-segments";
import type { SideBySide } from "./use-side-by-side";
import { useUndoKey } from "./use-undo-key";
import { useTargetPassage } from "./use-target-passage";
import type { MeetingTarget, MeetingView } from "./use-view";
import type { SegmentListHandle } from "./use-virtual-rows";
import { PANEL, WorkspaceBody, WorkspaceHead } from "./workspace-frame";
import { WorkspaceTabBar } from "./workspace-tab-bar";

interface TranscriptViewProps {
  transcript: Transcript;
  summary: Resource<MeetingSummary>;
  view: MeetingView;
  sideBySide: SideBySide;
  /** The place a link led to. */
  target: MeetingTarget | null;
  /** Where the draft was being read. */
  place: RefObject<TalkPlace | null>;
  onView: (view: MeetingView) => void;
  onEdited: (transcript: Transcript) => void;
}

/** The header, summary and transcript, inside the tabs of the meeting. */
export function TranscriptView(props: TranscriptViewProps) {
  const { transcript, summary, view, sideBySide, target, place, onView, onEdited } = props;
  const { meeting, speakers, canUndo } = transcript;
  const list = useRef<SegmentListHandle>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const [dialog, setDialog] = useState<TranscriptDialog>(null);

  const filter = useSegments(transcript);
  const { visible } = filter;
  useReturnToPlace(place, visible, list);
  const markedId = useTargetPassage(target, filter, list);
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
  const edits = useEdits(meeting.id, onEdited);
  const audible = meeting.audioState === "available";
  useMeetingPlayer(meeting, audible, view === "transcript");
  const playingId = usePlayer((s) => (s.playing ? s.passageId : null));
  const heardId = useHeardPassage(visible);
  // Wherever the sound is moved to, the list goes along again.
  const seekTo = useCallback((ms: number) => {
    seek(ms);
    list.current?.follow();
  }, []);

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
      assignNew: (segment) => setDialog({ speakerFor: segment }),
      copy: (segment) => void edits.copy(segment.text),
      flag: (segment) => void edits.flag(segment),
      play: audible ? togglePassage : null,
      seek: audible ? (segment) => seekTo(segment.startMs) : null,
    }),
    [edits, audible, seekTo, setActiveId, setEditingId],
  );

  const tools =
    view === "transcript"
      ? transcriptTools(transcript, {
          ...searching,
          onUndo: undo,
          onHistory: () => setDialog("history"),
          onEditSpeakers: () => setDialog("speakers"),
        })
      : searching;

  const summarising =
    summary.data?.state.kind === "waiting" || summary.data?.state.kind === "writing";

  return (
    <>
      <WorkspaceHead sideBySide={sideBySide}>
        <TranscriptHeader
          meeting={meeting}
          people={peopleOf(speakers)}
          tools={tools}
          copyTranscript={() => formatTranscript(transcript)}
          searchRef={searchInput}
          aside={view === "transcript" && <ToCheck filter={filter} onStep={passage.stepFlagged} />}
        />
        <WorkspaceTabBar summarising={summarising} sideBySide={sideBySide} />
      </WorkspaceHead>
      <WorkspaceBody meetingId={meeting.id} view={view} sideBySide={sideBySide}>
        <TabPanel value="summary" className={PANEL}>
          <div className={`${READING} flex min-h-full flex-col pt-6`}>
            <JobBanner meeting={meeting} />
            <SummaryPanel meetingId={meeting.id} resource={summary} />
          </div>
        </TabPanel>
        {/* Stays in the page, so that coming back finds the same place. */}
        <TabPanel
          value="transcript"
          forceMount
          hidden={view !== "transcript"}
          className="relative flex min-h-0 flex-1 flex-col outline-none"
        >
          <TranscriptPanel
            ref={list}
            meeting={meeting}
            filter={filter}
            speakers={speakers}
            handlers={handlers}
            search={search}
            activeId={passage.activeId}
            editingId={passage.editingId}
            playingId={playingId}
            heardId={audible ? heardId : null}
            onSeek={audible ? seekTo : null}
            markedId={markedId}
            onActive={setActiveId}
            onSave={(id, text) => {
              void edits.text(id, text);
              finishEditing(id);
            }}
            onCancel={finishEditing}
          />
        </TabPanel>
      </WorkspaceBody>
      <TranscriptDialogs transcript={transcript} open={dialog} onOpen={setDialog} onEdited={onEdited} />
    </>
  );
}
