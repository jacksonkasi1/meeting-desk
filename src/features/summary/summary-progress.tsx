import { StageProgress } from "@/components/stage-progress";
import { percent } from "@/lib/format";
import type { SummaryState } from "@/types";

export type Working = Extract<SummaryState, { kind: "waiting" | "writing" }>;

export const isWorking = (state: SummaryState): state is Working =>
  state.kind === "waiting" || state.kind === "writing";

export function SummaryProgress({ state }: { state: Working }) {
  if (state.kind === "waiting") return <StageProgress label="Waiting to start" value={null} waiting />;
  const { progress } = state;
  return (
    <StageProgress
      label="Writing the summary"
      value={progress}
      facts={progress === null ? undefined : percent(progress)}
    />
  );
}
