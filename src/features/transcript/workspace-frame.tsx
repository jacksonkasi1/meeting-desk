import type { ReactNode } from "react";
import { READING } from "@/components/page";
import { cn } from "@/lib/cn";
import { ThoughtsSidePane } from "./thoughts-side-pane";
import type { SideBySide } from "./use-side-by-side";
import type { MeetingView } from "./use-view";

export const PANEL = "gutter min-h-0 flex-1 overflow-y-auto outline-none animate-fade-in";

/** Side by side takes more width. Its left edge is that of the words below. */
export const workspaceColumn = ({ active }: SideBySide): string =>
  cn(READING, active && "max-w-wide @xl:px-5 @5xl:px-8");

/** The part of a meeting that stays above what scrolls. */
export function WorkspaceHead({ sideBySide, children }: { sideBySide: SideBySide; children: ReactNode }) {
  return (
    <div className="gutter shrink-0 overflow-hidden">
      <div className={workspaceColumn(sideBySide)}>{children}</div>
    </div>
  );
}

interface WorkspaceBodyProps {
  meetingId: string;
  view: MeetingView;
  sideBySide: SideBySide;
  /** The panels of Transcript and Summary. */
  children: ReactNode;
}

/** Transcript or Summary, with the thoughts beside it if wanted. My thoughts has a panel of its own. */
export function WorkspaceBody({ meetingId, view, sideBySide, children }: WorkspaceBodyProps) {
  const split = sideBySide.active;
  return (
    <div className={cn("flex min-h-0 flex-1", split && "mx-auto w-full max-w-wide", view === "notes" && "hidden")}>
      <div className="@container flex min-h-0 min-w-0 flex-1 flex-col">{children}</div>
      {split && view !== "notes" && <ThoughtsSidePane meetingId={meetingId} room={sideBySide.room} />}
    </div>
  );
}
