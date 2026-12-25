import { Copy, Flag, FlagOff, Pencil, Play, Square, UserRound } from "lucide-react";
import type { MenuAction, MenuGroups } from "@/components/ui/menu-items";
import type { Segment, Speaker } from "@/types";
import { SpeakerDot, UNKNOWN_LABEL } from "./speakers";

export interface SegmentHandlers {
  edit: (segment: Segment) => void;
  assign: (segment: Segment, speakerId: string | null) => void;
  assignNew: (segment: Segment) => void;
  copy: (segment: Segment) => void;
  flag: (segment: Segment) => void;
  /** Null when the audio is gone. */
  play: ((segment: Segment) => void) | null;
  /** Moves the player to where the passage begins. Null when the audio is gone. */
  seek: ((segment: Segment) => void) | null;
}

/** What can be done with a passage: the buttons beside it, and its right-click menu. */
export function segmentActions(segment: Segment, speakers: Speaker[], on: SegmentHandlers): MenuAction[] {
  const flagged = segment.review.length > 0;
  return [
    { id: "edit", label: "Edit text", icon: <Pencil />, shortcut: "Return", run: () => on.edit(segment) },
    {
      id: "speaker",
      label: "Change speaker",
      icon: <UserRound />,
      more: speakerChoices(segment, speakers, on),
    },
    { id: "copy", label: "Copy text", icon: <Copy />, shortcut: "C", run: () => on.copy(segment) },
    {
      id: "flag",
      label: flagged ? "Mark as checked" : "Flag for review",
      icon: flagged ? <FlagOff /> : <Flag />,
      shortcut: "F",
      run: () => on.flag(segment),
    },
  ];
}

/** With Play first, which has its own button beside the speaker's name. */
export function segmentMenu(
  segment: Segment,
  speakers: Speaker[],
  on: SegmentHandlers,
  playing: boolean,
): MenuGroups {
  const { play } = on;
  return [
    [
      play && {
        id: "play",
        label: playing ? "Stop" : "Play",
        icon: playing ? <Square /> : <Play />,
        shortcut: "P",
        run: () => play(segment),
      },
    ],
    segmentActions(segment, speakers, on),
  ];
}

function speakerChoices(segment: Segment, speakers: Speaker[], on: SegmentHandlers): MenuGroups {
  return [
    [
      ...speakers.map((speaker) => ({
        id: speaker.id,
        label: speaker.name,
        icon: <SpeakerDot speaker={speaker} />,
        disabled: speaker.id === segment.speakerId,
        run: () => on.assign(segment, speaker.id),
      })),
      {
        id: "unknown",
        label: UNKNOWN_LABEL,
        icon: <SpeakerDot speaker={null} />,
        disabled: segment.speakerId === null,
        run: () => on.assign(segment, null),
      },
    ],
    [{ id: "new", label: "New speaker…", run: () => on.assignNew(segment) }],
  ];
}
