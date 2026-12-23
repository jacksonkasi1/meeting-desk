import { LoaderCircle, Mic } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { COLUMN } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import { startRecording } from "@/stores/nav";
import { type StartProblem, useStarting } from "@/stores/starting";
import { PermissionNote } from "./permission-note";

/** The recording screen before a recording runs: starting, or why it can't. */
export function NotRecording() {
  const phase = useStarting((s) => s.phase);
  const problem = useStarting((s) => s.problem);
  if (phase !== "idle") return <Starting asking={phase === "asking"} />;
  if (problem) return <CannotStart problem={problem} />;
  return (
    <EmptyState
      icon={Mic}
      title="Nothing is recording"
      actions={
        <Button variant="primary" onClick={startRecording}>
          Start Recording
        </Button>
      }
    />
  );
}

function Starting({ asking }: { asking: boolean }) {
  return (
    <div role="status" className="flex h-full flex-col items-center justify-center gap-3 px-8 text-center">
      <LoaderCircle aria-hidden className="size-6 animate-spin text-muted" />
      <p className="text-reading text-muted">
        {asking ? "Allow Meeting Desk to use the microphone, and recording starts." : "Starting…"}
      </p>
    </div>
  );
}

function CannotStart({ problem }: { problem: StartProblem }) {
  return (
    <div className={cn(COLUMN, "max-w-dialog pt-24")}>
      <h1 className="mb-4 text-heading font-semibold">Recording hasn't started</h1>
      <Problem problem={problem} />
      <Button variant="primary" onClick={startRecording} className="mt-5">
        Try Again
      </Button>
    </div>
  );
}

function Problem({ problem }: { problem: StartProblem }) {
  switch (problem.kind) {
    case "permission":
      return <PermissionNote permission={problem.permission} onRequest={startRecording} />;
    case "no-microphone":
      return (
        <Note tone="warn" role="alert">
          No microphone is connected. Connect one, then try again.
        </Note>
      );
    case "error":
      return <ErrorNote error={problem.error} />;
  }
}
