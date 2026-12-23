import { Clock, RotateCcw, X } from "lucide-react";
import { Dialog as Radix } from "radix-ui";
import { useEffect, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useReturnFocus } from "@/hooks/use-return-focus";
import { cn } from "@/lib/cn";
import { clock, dateTime } from "@/lib/format";
import { api } from "@/services/api";
import { attempt, notify } from "@/stores/toasts";
import type { Speaker, Transcript, TranscriptVersion, TranscriptVersionInfo } from "@/types";
import { diffWords } from "./diff";
import { speakerColor, UNKNOWN_LABEL } from "./speakers";

interface VersionHistoryProps {
  transcript: Transcript;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRestored: (transcript: Transcript) => void;
}

/** Google Docs-style version timeline with preview, change highlighting, and restore. */
export function VersionHistory({ transcript, open, onOpenChange, onRestored }: VersionHistoryProps) {
  const { meeting } = transcript;
  const returnFocus = useReturnFocus(open);
  const [loadedList, setLoadedList] = useState<{ meetingId: string; items: TranscriptVersionInfo[] } | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loadedPair, setLoadedPair] = useState<{
    key: string;
    preview: TranscriptVersion | null;
    compare: TranscriptVersion | null;
  } | null>(null);
  const [showChanges, setShowChanges] = useState(true);
  const [restoring, setRestoring] = useState(false);

  useEffect(() => {
    if (!open) return;
    let active = true;
    void attempt(() => api.listTranscriptVersions(meeting.id)).then((items) => {
      if (!active || !items) return;
      setLoadedList({ meetingId: meeting.id, items });
      setSelectedId((prev) => (prev && items.some((v) => v.id === prev) ? prev : items[0]?.id ?? null));
    });
    return () => {
      active = false;
    };
  }, [open, meeting.id]);

  const versions = loadedList?.meetingId === meeting.id ? loadedList.items : null;
  const activeId = selectedId && versions?.some((v) => v.id === selectedId) ? selectedId : versions?.[0]?.id ?? null;
  const selectedIndex = versions && activeId ? versions.findIndex((v) => v.id === activeId) : -1;
  const selectedInfo = selectedIndex >= 0 && versions ? versions[selectedIndex] : null;
  const isCurrent = selectedIndex === 0;
  // Older versions compare to their predecessor; the original compares to the latest version.
  const compareInfo =
    versions && selectedIndex >= 0
      ? versions[selectedIndex + 1] ?? (versions.length > 1 ? versions[0] : null)
      : null;
  const compareId = compareInfo && compareInfo.id !== activeId ? compareInfo.id : null;
  const pairKey = activeId ? `${meeting.id}:${activeId}:${compareId ?? ""}` : null;

  useEffect(() => {
    if (!open || !activeId || !pairKey) return;
    let active = true;
    void Promise.all([
      attempt(() => api.getTranscriptVersion(meeting.id, activeId)),
      compareId ? attempt(() => api.getTranscriptVersion(meeting.id, compareId)) : Promise.resolve(null),
    ]).then(([target, base]) => {
      if (!active) return;
      setLoadedPair({ key: pairKey, preview: target ?? null, compare: base ?? null });
    });
    return () => {
      active = false;
    };
  }, [open, meeting.id, activeId, compareId, pairKey]);

  const preview = pairKey && loadedPair?.key === pairKey ? loadedPair.preview : null;
  const compare = pairKey && loadedPair?.key === pairKey ? loadedPair.compare : null;

  const restore = async () => {
    if (!selectedInfo || isCurrent) return;
    setRestoring(true);
    const updated = await attempt(() => api.restoreTranscriptVersion(meeting.id, selectedInfo.id));
    setRestoring(false);
    if (!updated) return;
    onRestored(updated);
    notify("Version restored");
    onOpenChange(false);
  };

  return (
    <Radix.Root open={open} onOpenChange={onOpenChange}>
      <Radix.Portal>
        <Radix.Overlay className="fixed inset-0 z-40 bg-scrim animate-fade-in" />
        <Radix.Content
          onCloseAutoFocus={returnFocus}
          aria-describedby={undefined}
          className="fixed inset-y-0 right-0 z-40 flex w-history max-w-full flex-col bg-raised shadow-modal animate-sheet-in"
        >
          <header className="flex shrink-0 items-center justify-between gap-4 border-b border-line px-6 py-4">
            <div className="min-w-0">
              <Radix.Title className="text-heading font-semibold">Version history</Radix.Title>
              <p className="mt-0.5 truncate text-caption text-muted">{meeting.title}</p>
            </div>
            <Radix.Close asChild>
              <Button variant="ghost" aria-label="Close" className="size-8 shrink-0 px-0">
                <X />
              </Button>
            </Radix.Close>
          </header>

          <div className="flex min-h-0 flex-1">
            <aside
              aria-label="Versions"
              className="w-60 shrink-0 overflow-y-auto border-r border-line bg-preview p-3"
            >
              {versions === null ? (
                <p className="px-2 py-4 text-label text-muted">Loading versions…</p>
              ) : versions.length === 0 ? (
                <p className="px-2 py-4 text-label text-muted">No saved versions yet.</p>
              ) : (
                <ul className="space-y-1">
                  {versions.map((version, index) => {
                    const active = version.id === activeId;
                    return (
                      <li key={version.id}>
                        <button
                          type="button"
                          onClick={() => setSelectedId(version.id)}
                          aria-current={active ? "true" : undefined}
                          className={cn(
                            "w-full rounded-control px-3 py-2.5 text-left transition-colors",
                            active ? "bg-press text-ink" : "hover:bg-hover text-ink/90",
                          )}
                        >
                          <div className="flex items-center gap-1.5">
                            <span className="min-w-0 truncate text-label font-medium">
                              {version.label}
                            </span>
                            {index === 0 && <Badge tone="accent">Current</Badge>}
                            {version.isOriginal && index !== 0 && (
                              <Badge tone="neutral">Original</Badge>
                            )}
                          </div>
                          <p className="mt-1 flex items-center gap-1.5 text-caption text-muted tabular-nums">
                            <Clock aria-hidden className="size-3 shrink-0" />
                            {dateTime(version.atMs)}
                          </p>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </aside>

            <section aria-label="Version preview" className="flex min-w-0 flex-1 flex-col">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-3">
                <label className="flex cursor-pointer items-center gap-2.5 text-label font-medium text-ink">
                  <Switch
                    label="Show changes"
                    checked={showChanges}
                    onChange={setShowChanges}
                  />
                  <span>Show changes</span>
                </label>
                {selectedInfo && !isCurrent && (
                  <Button
                    size="sm"
                    variant="primary"
                    disabled={restoring || !preview}
                    onClick={() => void restore()}
                  >
                    <RotateCcw className="size-3.5" />
                    {restoring ? "Restoring…" : "Restore this version"}
                  </Button>
                )}
              </div>

              <div className="min-h-0 flex-1 overflow-y-auto px-6 py-4">
                {!preview ? (
                  <p className="text-label text-muted">
                    {versions?.length === 0 ? "Make an edit to create your first version." : "Loading preview…"}
                  </p>
                ) : (
                  <VersionPreview
                    version={preview}
                    compare={showChanges ? compare : null}
                    comparingForward={Boolean(versions && selectedIndex === versions.length - 1)}
                  />
                )}
              </div>
            </section>
          </div>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

interface VersionPreviewProps {
  version: TranscriptVersion;
  compare: TranscriptVersion | null;
  comparingForward: boolean;
}

function VersionPreview({ version, compare, comparingForward }: VersionPreviewProps) {
  const speakers = new Map(version.speakers.map((s) => [s.id, s]));
  const compareSpeakers = new Map((compare?.speakers ?? []).map((s) => [s.id, s]));
  const compareSegments = new Map((compare?.segments ?? []).map((s) => [s.id, s]));

  // For the original version, show changes from original → current so edits stand out.
  const beforeMap = comparingForward ? null : compareSegments;

  return (
    <div className="space-y-4">
      {compare && (
        <p className="text-caption text-muted">
          {comparingForward
            ? "Showing changes made since this original transcript."
            : "Highlighting changes compared with the previous version."}
        </p>
      )}
      {version.segments.map((segment) => {
        const other = compare ? compareSegments.get(segment.id) : undefined;
        const speaker = segment.speakerId ? speakers.get(segment.speakerId) ?? null : null;
        const otherSpeaker = other?.speakerId
          ? compareSpeakers.get(other.speakerId) ?? null
          : null;
        const speakerChanged =
          compare && other && (speaker?.name ?? null) !== (otherSpeaker?.name ?? null);
        const beforeText = compare && other ? (beforeMap ? other.text : segment.text) : segment.text;
        const afterText = compare && other ? (beforeMap ? segment.text : other.text) : segment.text;
        const parts = compare && other && beforeText !== afterText ? diffWords(beforeText, afterText) : null;

        return (
          <article key={segment.id} className="space-y-1">
            <div className="flex flex-wrap items-center gap-2 text-caption">
              <SpeakerLabel speaker={speaker} hasSpeakers={version.speakers.length > 0} />
              {speakerChanged && (
                <span className="rounded-control bg-diff-add-soft px-1.5 py-0.5 text-micro font-medium text-diff-add-text">
                  {comparingForward
                    ? `→ ${otherSpeaker?.name ?? UNKNOWN_LABEL}`
                    : `was ${otherSpeaker?.name ?? UNKNOWN_LABEL}`}
                </span>
              )}
              <time className="text-muted tabular-nums">{clock(segment.startMs)}</time>
            </div>
            <p className="rounded-card bg-subtle px-3.5 py-2.5 text-label leading-relaxed break-words whitespace-pre-wrap">
              {parts
                ? parts.map((part, idx) => {
                    if (part.kind === "added") {
                      return (
                        <ins
                          key={idx}
                          className="rounded-sm bg-diff-add-soft px-0.5 text-diff-add-text no-underline"
                        >
                          {part.text}
                        </ins>
                      );
                    }
                    if (part.kind === "removed") {
                      return (
                        <del
                          key={idx}
                          className="rounded-sm bg-diff-remove-soft px-0.5 text-diff-remove-text line-through"
                        >
                          {part.text}
                        </del>
                      );
                    }
                    return <span key={idx}>{part.text}</span>;
                  })
                : segment.text}
            </p>
          </article>
        );
      })}
    </div>
  );
}

function SpeakerLabel({ speaker, hasSpeakers }: { speaker: Speaker | null; hasSpeakers: boolean }) {
  if (!hasSpeakers) return null;
  return (
    <span
      className={cn("font-semibold", !speaker && "text-muted")}
      style={speaker ? { color: speakerColor(speaker) } : undefined}
    >
      {speaker?.name ?? UNKNOWN_LABEL}
    </span>
  );
}
