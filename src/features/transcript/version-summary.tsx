import type { TranscriptVersionInfo, UsedModel } from "@/types";

/** What is known about a model, even after it was removed. */
export const modelName = (model: UsedModel) => model.name ?? "A model you removed";

const speakersBy = (version: TranscriptVersionInfo) =>
  version.models.speaker ? modelName(version.models.speaker) : "Not used";

interface VersionSummaryProps {
  version: TranscriptVersionInfo;
  /** The version it is compared with. */
  other: TranscriptVersionInfo | null;
  otherIs: "before" | "after";
  /** Passages that differ; null while that is not shown. */
  changes: number | null;
}

/** Which models made a version, and how much it differs from the other one. */
export function VersionSummary({ version, other, otherIs, changes }: VersionSummaryProps) {
  const { speech } = version.models;
  const otherSpeech = other?.models.speech;
  return (
    <dl
      aria-label="About this version"
      className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 border-b border-line px-6 py-3 text-label"
    >
      {speech && (
        <>
          <Fact
            term="Speech model"
            value={modelName(speech)}
            other={otherSpeech && otherSpeech.id !== speech.id ? modelName(otherSpeech) : null}
            otherIs={otherIs}
          />
          <Fact
            term="Speaker model"
            value={speakersBy(version)}
            other={
              otherSpeech && other.models.speaker?.id !== version.models.speaker?.id
                ? speakersBy(other)
                : null
            }
            otherIs={otherIs}
          />
        </>
      )}
      <Fact
        term="Speakers"
        value={String(version.speakerCount)}
        other={other && other.speakerCount !== version.speakerCount ? String(other.speakerCount) : null}
        otherIs={otherIs}
      />
      {changes !== null && <Fact term="Changes" value={changesText(changes, otherIs)} />}
    </dl>
  );
}

function changesText(changes: number, otherIs: "before" | "after") {
  const where = otherIs === "before" ? "from the version before" : "since this version";
  if (changes === 0) return `Nothing changed ${where}`;
  return `${changes} ${changes === 1 ? "passage" : "passages"} changed ${where}`;
}

interface FactProps {
  term: string;
  value: string;
  other?: string | null;
  otherIs?: "before" | "after";
}

function Fact({ term, value, other, otherIs }: FactProps) {
  return (
    <>
      <dt className="text-muted">{term}</dt>
      <dd className="min-w-0 break-words">
        {value}
        {other && (
          <span className="text-muted">
            {" "}
            ({otherIs === "before" ? "before" : "now"}: {other})
          </span>
        )}
      </dd>
    </>
  );
}
