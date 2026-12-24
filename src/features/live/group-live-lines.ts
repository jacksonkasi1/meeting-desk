import type { LiveLine, LiveSpeaker } from "@/types";
import { liveSpeakerKey } from "./live-speakers";

/** A pause or long turn begins a new soft block without repeating the name. */
export const PAUSE_SPLIT_MS = 20_000;
export const BLOCK_SPLIT_MS = 90_000;

export interface LiveBlock {
  key: string;
  startMs: number;
  lines: LiveLine[];
  hasUnsettled: boolean;
}

export interface LiveGroup {
  key: string;
  speaker: LiveSpeaker | null;
  blocks: LiveBlock[];
  hasUnsettled: boolean;
}

export const textOfBlock = ({ lines }: LiveBlock): string => lines.map(({ text }) => text.trim()).join(" ");

export function startsNewBlock(
  blockStartMs: number,
  previousStartMs: number,
  nextStartMs: number,
): boolean {
  return (
    nextStartMs - previousStartMs >= PAUSE_SPLIT_MS ||
    nextStartMs - blockStartMs >= BLOCK_SPLIT_MS
  );
}

/**
 * Consecutive lines from the same guessed speaker form one group.
 * Null-speaker lines stay separate plain paragraphs because they may be different people.
 */
export function groupLiveLines(lines: LiveLine[]): LiveGroup[] {
  const groups: LiveGroup[] = [];
  for (const line of lines) {
    const speaker = line.speaker ?? null;
    const key = liveSpeakerKey(speaker);
    const lastGroup = groups.at(-1);
    const lastSpeakerKey = lastGroup ? liveSpeakerKey(lastGroup.speaker) : null;

    if (!key || !lastGroup || lastSpeakerKey !== key) {
      groups.push({
        key: `g-${line.id}`,
        speaker,
        hasUnsettled: !line.settled,
        blocks: [
          {
            key: `b-${line.id}`,
            startMs: line.startMs,
            lines: [line],
            hasUnsettled: !line.settled,
          },
        ],
      });
      continue;
    }

    const lastBlock = lastGroup.blocks.at(-1);
    const lastLine = lastBlock?.lines.at(-1);
    if (!lastBlock || !lastLine || startsNewBlock(lastBlock.startMs, lastLine.startMs, line.startMs)) {
      lastGroup.blocks.push({
        key: `b-${line.id}`,
        startMs: line.startMs,
        lines: [line],
        hasUnsettled: !line.settled,
      });
    } else {
      lastBlock.lines.push(line);
      if (!line.settled) lastBlock.hasUnsettled = true;
    }
    if (!line.settled) lastGroup.hasUnsettled = true;
  }
  return groups;
}

/** Whether nothing was said or corrected in it. Lines that did not change stay the same objects. */
export function sameGroup(before: LiveGroup, after: LiveGroup): boolean {
  return (
    before.blocks.length === after.blocks.length &&
    before.blocks.every(({ lines }, at) => {
      const now = after.blocks[at]?.lines;
      return now?.length === lines.length && lines.every((line, index) => line === now[index]);
    })
  );
}
