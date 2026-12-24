import { Progress } from "@/components/ui/progress";

interface StageProgressProps {
  label: string;
  /** 0 to 1, or null when the amount done cannot be measured. */
  value: number | null;
  /** Such as the percentage and the time left. */
  facts?: string;
  /** Nothing moves while it only waits. */
  waiting?: boolean;
}

/** What is being done now, with a bar under it. */
export function StageProgress({ label, value, facts, waiting }: StageProgressProps) {
  return (
    <div>
      <div className="mb-2 flex justify-between gap-4 text-label">
        <span>{label}</span>
        <span className="text-muted tabular-nums">{facts}</span>
      </div>
      {!waiting && <Progress label={label} value={value} />}
    </div>
  );
}
