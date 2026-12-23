import type { Segment, Speaker } from "@/types";
import { type DiffPart, diffWords } from "./diff";

type Side = "before" | "after";

export interface Passages {
  segments: Segment[];
  speakers: Speaker[];
}

export interface ComparedPassage {
  key: string;
  startMs: number;
  /** Null for words that only the other version has. */
  segment: Segment | null;
  parts: DiffPart[];
  /** Who spoke in the other version, if that differs. */
  otherSpeaker: { name: string | null } | null;
  changed: boolean;
}

interface Group {
  shown: Segment[];
  other: Segment[];
}

/**
 * Marks what differs between the version on screen and another one. An edit
 * keeps its passages. A new transcription divides the meeting anew, so there
 * the passages spoken at the same time are compared together.
 */
export function compareVersions(shown: Passages, other: Passages, shownIs: Side): ComparedPassage[] {
  const names = (passages: Passages) => new Map(passages.speakers.map((s) => [s.id, s.name]));
  const shownNames = names(shown);
  const otherNames = names(other);
  const ids = new Set(other.segments.map((s) => s.id));
  const sameTranscription = shown.segments.some((s) => ids.has(s.id));
  const groups = sameTranscription
    ? pairById(shown.segments, other.segments)
    : groupByTime(shown.segments, other.segments);

  return groups.flatMap((group): ComparedPassage[] => {
    const ours = textOf(group.shown);
    const theirs = textOf(group.other);
    const parts = shownIs === "after" ? diffWords(theirs, ours) : diffWords(ours, theirs);
    if (group.shown.length === 0) {
      const first = group.other[0];
      return first && theirs
        ? [{ key: first.id, startMs: first.startMs, segment: null, parts, otherSpeaker: null, changed: true }]
        : [];
    }
    const split = splitParts(parts, group.shown, shownIs);
    return group.shown.map((segment, i) => {
      const own = split[i] ?? [];
      const match = closest(segment, group.other);
      const name = nameOf(segment, shownNames);
      const otherName = match ? nameOf(match, otherNames) : name;
      const otherSpeaker = name === otherName ? null : { name: otherName };
      return {
        key: segment.id,
        startMs: segment.startMs,
        segment,
        parts: own,
        otherSpeaker,
        changed: otherSpeaker !== null || own.some((p) => p.kind !== "same" && p.text.trim() !== ""),
      };
    });
  });
}

const textOf = (segments: Segment[]) => segments.map((s) => s.text).join(" ");

const nameOf = (segment: Segment, names: Map<string, string>) =>
  (segment.speakerId && names.get(segment.speakerId)) || null;

const overlap = (a: Segment, b: Segment) =>
  Math.min(a.endMs, b.endMs) - Math.max(a.startMs, b.startMs);

/** Passages mostly spoken at the same time; edges that merely touch do not count. */
const together = (a: Segment, b: Segment) =>
  overlap(a, b) * 2 > Math.min(a.endMs - a.startMs, b.endMs - b.startMs);

function closest(segment: Segment, among: Segment[]): Segment | null {
  return among.reduce<Segment | null>(
    (best, s) => (!best || overlap(segment, s) > overlap(segment, best) ? s : best),
    null,
  );
}

function pairById(shown: Segment[], other: Segment[]): Group[] {
  const byId = new Map(other.map((s) => [s.id, s]));
  return shown.map((segment) => {
    const match = byId.get(segment.id);
    return { shown: [segment], other: match ? [match] : [] };
  });
}

function groupByTime(shown: Segment[], other: Segment[]): Group[] {
  let groups: Group[] = shown.map((s) => ({ shown: [s], other: [] }));
  for (const segment of other) {
    const joined: Group = { shown: [], other: [] };
    const rest: Group[] = [];
    for (const group of groups) {
      if (group.shown.some((s) => together(s, segment))) {
        joined.shown.push(...group.shown);
        joined.other.push(...group.other);
      } else {
        rest.push(group);
      }
    }
    joined.other.push(segment);
    groups = [...rest, joined];
  }
  const start = (g: Group) => Math.min(...[...g.shown, ...g.other].map((s) => s.startMs));
  return groups.sort((a, b) => start(a) - start(b));
}

/** Gives each passage on screen its share of the compared words. */
function splitParts(parts: DiffPart[], segments: Segment[], shownIs: Side): DiffPart[][] {
  const absent = shownIs === "after" ? "removed" : "added";
  const out: DiffPart[][] = segments.map(() => []);
  let at = 0;
  let left = segments[0]?.text.length ?? 0;
  for (const part of parts) {
    if (part.kind === absent) {
      out[at]?.push(part);
      continue;
    }
    let text = part.text;
    while (text) {
      if (left === 0 && at < segments.length - 1) {
        // The space that joined two passages belongs to neither.
        text = text.slice(1);
        at += 1;
        left = segments[at]?.text.length ?? 0;
        continue;
      }
      const taken = text.slice(0, left || text.length);
      out[at]?.push({ kind: part.kind, text: taken });
      left = Math.max(0, left - taken.length);
      text = text.slice(taken.length);
    }
  }
  return out;
}
