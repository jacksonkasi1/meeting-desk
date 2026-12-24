import { useState } from "react";
import { Confirm } from "@/components/ui/confirm";
import { Row } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { plural } from "@/lib/format";

const NEVER = "never";
const DAYS = [30, 90, 180, 365];

/** Keeps a saved limit that is not one of the usual choices. */
function choices(days: number | null) {
  const all = days === null || DAYS.includes(days) ? DAYS : [...DAYS, days].sort((a, b) => a - b);
  return [
    { value: NEVER, label: "Never" },
    ...all.map((d) => ({ value: String(d), label: `After ${plural(d, "day")}` })),
  ];
}

interface TranscriptRetentionProps {
  days: number | null;
  onChange: (days: number | null) => void;
}

export function TranscriptRetention({ days, onChange }: TranscriptRetentionProps) {
  const [asking, setAsking] = useState<number | null>(null);
  const choose = (value: string) => {
    const next = value === NEVER ? null : Number(value);
    // A shorter limit can delete existing transcripts, so it is confirmed.
    if (next !== null && (days === null || next < days)) setAsking(next);
    else onChange(next);
  };
  return (
    <Row
      title="Delete transcripts"
      description="Permanently deletes the whole meeting, with any recording that is left and your notes."
    >
      <Select
        label="Delete transcripts"
        value={days === null ? NEVER : String(days)}
        options={choices(days)}
        onChange={choose}
        className="w-56"
      />
      {asking !== null && (
        <Confirm
          title={`Delete transcripts after ${plural(asking, "day")}?`}
          confirmLabel="Delete Old Transcripts"
          onConfirm={async () => onChange(asking)}
          onClose={() => setAsking(null)}
        >
          <p>Meetings already older than this are deleted too, with your notes. You can't undo this.</p>
        </Confirm>
      )}
    </Row>
  );
}
