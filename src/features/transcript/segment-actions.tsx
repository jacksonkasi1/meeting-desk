import { ActionMenu } from "@/components/ui/action-menu";
import type { Segment, Speaker } from "@/types";
import { RowButton } from "./row-button";
import { type SegmentHandlers, segmentActions } from "./segment-menu";

interface SegmentActionsProps {
  segment: Segment;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  /** Only the active row's buttons are in the Tab order. */
  tabIndex: number;
}

export function SegmentActions({ segment, speakers, handlers, tabIndex }: SegmentActionsProps) {
  return segmentActions(segment, speakers, handlers).map(({ id, label, icon, shortcut, run, more }) => {
    const look = { icon, label, tabIndex };
    if (!more) return <RowButton key={id} {...look} shortcut={shortcut} onClick={run} />;
    return <ActionMenu key={id} align="start" groups={() => more} trigger={<RowButton {...look} />} />;
  });
}
