import type { Transcript } from "@/types";
import type { Commands } from "./backend";
import { fail, found } from "./fail";
import { type State, transcriptOf } from "./state";
import { recount } from "./transcripts";

/** Finds the transcript, saves it for undo, applies the edit and recounts. */
function edit(state: State, owns: (t: Transcript) => boolean, change: (t: Transcript) => void) {
  const transcript = found([...state.transcripts.values()].find(owns));
  const { id } = transcript.meeting;
  state.undo.set(id, [...(state.undo.get(id) ?? []), structuredClone(transcript)]);
  change(transcript);
  transcript.canUndo = true;
  return recount(transcript);
}

const editSegment = (
  state: State,
  id: string,
  change: (segment: Transcript["segments"][number], transcript: Transcript) => void,
) => {
  const owns = (t: Transcript) => t.segments.some((s) => s.id === id);
  return edit(state, owns, (t) => change(found(t.segments.find((s) => s.id === id)), t));
};

export const transcriptCommands: Commands = {
  get_transcript: (state, { meetingId }) => found(transcriptOf(state, meetingId)),
  edit_segment: (state, { id, text }) =>
    editSegment(state, id, (s) => Object.assign(s, { text, edited: true, review: s.review.filter((r) => r !== "low_confidence") })),
  reassign_segment: (state, { id, speakerId }) =>
    editSegment(state, id, (s) => {
      s.speakerId = speakerId;
      s.review = s.review.filter((r) => r !== "uncertain_speaker");
    }),
  reassign_to_new_speaker: (state, { id, name }) =>
    editSegment(state, id, (s, t) => {
      const speakerId = `${t.meeting.id}-s${t.speakers.length}`;
      const color = t.speakers.length;
      t.speakers.push({ id: speakerId, name, renamed: true, color, segmentCount: 0, speechMs: 0 });
      s.speakerId = speakerId;
    }),
  set_segment_flag: (state, { id, flagged }) =>
    editSegment(state, id, (s) => {
      s.review = flagged ? [...s.review, "manual"] : [];
    }),
  rename_speaker: (state, { id, name }) =>
    edit(
      state,
      (t) => t.speakers.some((s) => s.id === id),
      (t) => Object.assign(found(t.speakers.find((s) => s.id === id)), { name, renamed: true }),
    ),
  merge_speakers: (state, { fromId, intoId }) =>
    edit(
      state,
      (t) => t.speakers.some((s) => s.id === fromId),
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
  play_segment: () => null,
  stop_playback: () => null,
};
