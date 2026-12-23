import { Copy, Flag, FlagOff, Pencil, UserRound } from "lucide-react";
import { Menu, MenuItem, MenuLabel, MenuSeparator } from "@/components/ui/menu";
import type { Segment, Speaker } from "@/types";
import { RowButton } from "./row-button";
import { SpeakerDot, UNKNOWN_LABEL } from "./speakers";

export interface SegmentHandlers {
  edit: (segment: Segment) => void;
  assign: (segment: Segment, speakerId: string | null) => void;
  assignNew: (segment: Segment) => void;
  copy: (segment: Segment) => void;
  flag: (segment: Segment) => void;
  /** Null when the audio is gone. */
  play: ((segment: Segment) => void) | null;
}

interface SegmentActionsProps {
  segment: Segment;
  speakers: Speaker[];
  handlers: SegmentHandlers;
  /** Only the active row's buttons are in the Tab order. */
  tabIndex: number;
}

export function SegmentActions({ segment, speakers, handlers, tabIndex }: SegmentActionsProps) {
  const flagged = segment.review.length > 0;
  return (
    <>
      <RowButton icon={Pencil} label="Edit text" tabIndex={tabIndex} onClick={() => handlers.edit(segment)} />
      <Menu trigger={<RowButton icon={UserRound} label="Change speaker" tabIndex={tabIndex} />}>
        <MenuLabel>Speaker</MenuLabel>
        {speakers.map((speaker) => (
          <MenuItem
            key={speaker.id}
            disabled={speaker.id === segment.speakerId}
            onSelect={() => handlers.assign(segment, speaker.id)}
          >
            <SpeakerDot speaker={speaker} />
            <span className="truncate">{speaker.name}</span>
          </MenuItem>
        ))}
        <MenuItem
          disabled={segment.speakerId === null}
          onSelect={() => handlers.assign(segment, null)}
        >
          <SpeakerDot speaker={null} />
          {UNKNOWN_LABEL}
        </MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={() => handlers.assignNew(segment)}>New speaker…</MenuItem>
      </Menu>
      <RowButton icon={Copy} label="Copy text" tabIndex={tabIndex} onClick={() => handlers.copy(segment)} />
      <RowButton
        icon={flagged ? FlagOff : Flag}
        label={flagged ? "Mark as checked" : "Flag for review"}
        tabIndex={tabIndex}
        onClick={() => handlers.flag(segment)}
      />
    </>
  );
}
