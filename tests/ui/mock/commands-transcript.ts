import type { Transcript, TranscriptVersion, TranscriptVersionInfo, UsedModels } from "@/types";
import type { Commands } from "./backend";
import { fail, found } from "./fail";
import { makeModels } from "./models";
import { type State, transcriptOf } from "./state";
import { recount } from "./transcripts";

const madeBy = (transcript: Transcript): UsedModels => {
  const { speechModel, speakerModel } = transcript.meeting;
  const used = (id: string | null) =>
    id ? { id, name: makeModels().find((m) => m.descriptor.id === id)?.descriptor.name ?? null } : null;
  return { speech: used(speechModel), speaker: used(speakerModel) };
};

export type SavedVersion = TranscriptVersion & { models: UsedModels };

let nextVersion = 1;

function ensureOriginalVersion(state: State, transcript: Transcript) {
  const { id } = transcript.meeting;
  if (state.versions.has(id) || transcript.segments.length === 0) return;
  const original: SavedVersion = {
    id: `v-${nextVersion++}`,
    atMs: transcript.meeting.createdAtMs,
    label: "Original transcript",
    isOriginal: true,
    speakers: structuredClone(transcript.speakers),
    segments: structuredClone(transcript.segments),
    models: madeBy(transcript),
  };
  state.versions.set(id, [original]);
}

function recordVersion(state: State, transcript: Transcript, label: string, isOriginal = false) {
  const { id } = transcript.meeting;
  const existing = state.versions.get(id) ?? [];
  const lastAt = existing.length ? Math.max(...existing.map((v) => v.atMs)) : transcript.meeting.createdAtMs;
  const entry: SavedVersion = {
    id: `v-${nextVersion++}`,
    atMs: Math.max(Date.now(), lastAt + 1000),
    label,
    isOriginal,
    speakers: structuredClone(transcript.speakers),
    segments: structuredClone(transcript.segments),
    models: madeBy(transcript),
  };
  state.versions.set(id, [entry, ...existing]);
}

function toVersionInfo(v: SavedVersion): TranscriptVersionInfo {
  return {
    id: v.id,
    atMs: v.atMs,
    label: v.label,
    isOriginal: v.isOriginal,
    speakerCount: v.speakers.length,
    segmentCount: v.segments.length,
    models: v.models,
  };
}

/** Finds the transcript, saves it for undo, applies the edit and recounts. */
function edit(
  state: State,
  owns: (t: Transcript) => boolean,
  versionLabel: string | null,
  change: (t: Transcript) => void,
) {
  const transcript = found([...state.transcripts.values()].find(owns));
  const { id } = transcript.meeting;
  if (versionLabel) ensureOriginalVersion(state, transcript);
  state.undo.set(id, [...(state.undo.get(id) ?? []), structuredClone(transcript)]);
  change(transcript);
  transcript.canUndo = true;
  const updated = recount(transcript);
  if (versionLabel) recordVersion(state, updated, versionLabel);
  return updated;
}

const editSegment = (
  state: State,
  id: string,
  versionLabel: string | null,
  change: (segment: Transcript["segments"][number], transcript: Transcript) => void,
) => {
  const owns = (t: Transcript) => t.segments.some((s) => s.id === id);
  return edit(state, owns, versionLabel, (t) => change(found(t.segments.find((s) => s.id === id)), t));
};

export const transcriptCommands: Commands = {
  get_transcript: (state, { meetingId }) => found(transcriptOf(state, meetingId)),
  edit_segment: (state, { id, text }) =>
    editSegment(state, id, "Edited text", (s) =>
      Object.assign(s, { text, edited: true, review: s.review.filter((r) => r !== "low_confidence") }),
    ),
  reassign_segment: (state, { id, speakerId }) =>
    editSegment(state, id, "Changed speaker", (s) => {
      s.speakerId = speakerId;
      s.review = s.review.filter((r) => r !== "uncertain_speaker");
    }),
  reassign_to_new_speaker: (state, { id, name }) =>
    editSegment(state, id, "Added speaker", (s, t) => {
      const speakerId = `${t.meeting.id}-s${t.speakers.length}`;
      const color = t.speakers.length;
      t.speakers.push({ id: speakerId, name, renamed: true, color, segmentCount: 0, speechMs: 0 });
      s.speakerId = speakerId;
    }),
  set_segment_flag: (state, { id, flagged }) =>
    editSegment(state, id, null, (s) => {
      s.review = flagged ? [...s.review, "manual"] : [];
    }),
  rename_speaker: (state, { id, name }) =>
    edit(
      state,
      (t) => t.speakers.some((s) => s.id === id),
      "Renamed speaker",
      (t) => Object.assign(found(t.speakers.find((s) => s.id === id)), { name, renamed: true }),
    ),
  merge_speakers: (state, { fromId, intoId }) =>
    edit(
      state,
      (t) => t.speakers.some((s) => s.id === fromId),
      "Merged speakers",
      (t) => {
        for (const s of t.segments) if (s.speakerId === fromId) s.speakerId = intoId;
        t.speakers = t.speakers.filter((s) => s.id !== fromId);
      },
    ),
  undo_edit: (state, { meetingId }) => {
    const history = state.undo.get(meetingId) ?? [];
    const before = history.pop() ?? fail("invalid_state", "There is nothing to undo.");
    state.transcripts.set(meetingId, before);
    return before;
  },
  list_transcript_versions: (state, { meetingId }) => {
    const transcript = found(transcriptOf(state, meetingId));
    ensureOriginalVersion(state, transcript);
    return (state.versions.get(meetingId) ?? []).map(toVersionInfo);
  },
  get_transcript_version: (state, { meetingId, versionId }) => {
    const transcript = found(transcriptOf(state, meetingId));
    ensureOriginalVersion(state, transcript);
    const list = state.versions.get(meetingId) ?? [];
    return structuredClone(found(list.find((v) => v.id === versionId)));
  },
  restore_transcript_version: (state, { meetingId, versionId }) => {
    const transcript = found(transcriptOf(state, meetingId));
    ensureOriginalVersion(state, transcript);
    const target = found((state.versions.get(meetingId) ?? []).find((v) => v.id === versionId));
    state.undo.set(meetingId, [...(state.undo.get(meetingId) ?? []), structuredClone(transcript)]);
    transcript.speakers = structuredClone(target.speakers);
    transcript.segments = structuredClone(target.segments);
    transcript.canUndo = true;
    const updated = recount(transcript);
    recordVersion(state, updated, target.isOriginal ? "Restored original" : "Restored version");
    return updated;
  },
  play_segment: () => null,
  stop_playback: () => null,
};
