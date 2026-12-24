import type { ReactNode } from "react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { go } from "@/stores/nav";

interface SummariseButtonProps extends Pick<ButtonProps, "variant" | "size"> {
  meetingId: string;
  children: ReactNode;
}

export function SummariseButton({ meetingId, children, ...look }: SummariseButtonProps) {
  const { busy, run } = useAction();
  return (
    <Button {...look} disabled={busy} onClick={() => void run(() => api.summarizeMeeting(meetingId))}>
      {children}
    </Button>
  );
}

export function CancelSummary({ meetingId }: { meetingId: string }) {
  const { busy, run } = useAction();
  return (
    <Button size="sm" disabled={busy} onClick={() => void run(() => api.cancelSummary(meetingId))}>
      Cancel
    </Button>
  );
}

export function ChooseSummaryModel(look: Pick<ButtonProps, "variant" | "size">) {
  return (
    <Button {...look} onClick={() => go({ name: "models", show: "summaries" })}>
      Open AI Models
    </Button>
  );
}
