import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import type { Speaker, TranscriptVersion } from "@/types";
import type { ComparedPassage } from "./compare-versions";
import type { DiffPart } from "./diff";
import { speakerColor, UNKNOWN_LABEL } from "./speakers";

interface VersionPreviewProps {
  version: Pick<TranscriptVersion, "speakers" | "segments">;
  /** Null shows the version as it is. */
  compared: ComparedPassage[] | null;
  otherIs: "before" | "after";
}

export function VersionPreview({ version, compared, otherIs }: VersionPreviewProps) {
  const speakers = new Map(version.speakers.map((s) => [s.id, s]));
  const passages: ComparedPassage[] =
    compared ??
    version.segments.map((segment) => ({
      key: segment.id,
      startMs: segment.startMs,
      segment,
      parts: [{ kind: "same", text: segment.text }],
      otherSpeaker: null,
      changed: false,
    }));

  return (
    <div className="space-y-4">
      {passages.map(({ key, startMs, segment, parts, otherSpeaker }) => (
        <article key={key} className="space-y-1">
          <div className="flex flex-wrap items-center gap-2 text-caption">
            {segment && speakers.size > 0 && (
              <SpeakerLabel speaker={speakers.get(segment.speakerId ?? "") ?? null} />
            )}
            {otherSpeaker && (
              <span className="rounded-control bg-diff-add-soft px-1.5 py-0.5 text-micro font-medium text-diff-add-text">
                {otherIs === "before" ? "was" : "→"} {otherSpeaker.name ?? UNKNOWN_LABEL}
              </span>
            )}
            <time className="text-muted tabular-nums">{clock(startMs)}</time>
          </div>
          <p className="rounded-card bg-subtle px-3.5 py-2.5 text-label leading-relaxed break-words whitespace-pre-wrap">
            {parts.map((part, i) => (
              <Words key={i} part={part} />
            ))}
          </p>
        </article>
      ))}
    </div>
  );
}

function Words({ part }: { part: DiffPart }) {
  if (part.kind === "added") {
    return (
      <ins className="rounded-sm bg-diff-add-soft px-0.5 text-diff-add-text no-underline">
        {part.text}
      </ins>
    );
  }
  if (part.kind === "removed") {
    return (
      <del className="rounded-sm bg-diff-remove-soft px-0.5 text-diff-remove-text line-through">
        {part.text}
      </del>
    );
  }
  return <span>{part.text}</span>;
}

function SpeakerLabel({ speaker }: { speaker: Speaker | null }) {
  return (
    <span
      className={cn("font-semibold", !speaker && "text-muted")}
      style={speaker ? { color: speakerColor(speaker) } : undefined}
    >
      {speaker?.name ?? UNKNOWN_LABEL}
    </span>
  );
}
