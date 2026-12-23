import { Filter } from "lucide-react";
import { useEffect, useEffectEvent, useMemo, useRef, useState } from "react";
import { EmptyState } from "@/components/empty-state";
import { NameDialog } from "@/components/name-dialog";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { useSearchRequest } from "@/hooks/use-search-request";
import { api } from "@/services/api";
import { attempt, notify } from "@/stores/toasts";
import type { Segment, Transcript } from "@/types";
import { Banners } from "./banners";
import { EditSpeakers } from "./edit-speakers";
import { formatTranscript } from "./format-transcript";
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
import type { SegmentListHandle } from "./use-virtual-rows";
import { VersionHistory } from "./version-history";

interface TranscriptViewProps {
  transcript: Transcript;
  onEdited: (transcript: Transcript) => void;
}

export function TranscriptView({ transcript, onEdited }: TranscriptViewProps) {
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
  const edits = useEdits(meeting.id, onEdited);
  const { playingId, toggle } = usePlayback();
  const audible = meeting.audioState === "available";

  const undo = () => void edits.undo();
  useUndoKey(undo, canUndo);
  useSearchRequest(() => {
    search.show();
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

  const copyTranscript = () => {
    void attempt(async () => {
      await navigator.clipboard.writeText(formatTranscript(transcript));
      return true;
    }).then((ok) => {
      if (ok) notify("Transcript copied");
    });
  };

  return (
    <div className="flex h-full flex-col">
      <div className="gutter shrink-0">
        <div className={cn(COLUMN, "pb-2")}>
          <TranscriptHeader
            meeting={meeting}
            tools={{
              search,
              canUndo,
              onUndo: undo,
              onCopy: copyTranscript,
              onHistory: () => setHistoryOpen(true),
              // There is nobody to rename when no speakers were identified.
              onEditSpeakers: speakers.length > 0 ? () => setEditingSpeakers(true) : null,
            }}
            searchRef={searchInput}
            aside={<ToCheck filter={filter} onStep={passage.stepFlagged} />}
          />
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
    </div>
  );
}
