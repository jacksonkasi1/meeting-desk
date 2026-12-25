import type {
  AssistantChange,
  AssistantMessage,
  AssistantScope,
  AssistantSource,
  Conversation,
  LibraryChange,
  NotesUndo,
  ProposedChange,
} from "@/types";
import { makePlan, makeSummary } from "./summaries";

const REVIEW = { meetingId: "m-review", meetingTitle: "Vendor onboarding review" };
const HOUR = 3_600_000;

export const SOURCES: AssistantSource[] = [
  { number: 1, ...REVIEW, part: "transcript", segmentId: "m-review-g6", startMs: 289_200, speaker: "Speaker 2", excerpt: "The draft says ninety days, and our policy is thirty. We should not sign until that is corrected." },
  { number: 2, ...REVIEW, part: "summary", segmentId: null, startMs: null, speaker: null, excerpt: "Start the contract review for the first two vendors." },
  { number: 3, meetingId: "m-done", meetingTitle: "Incident review", part: "transcript", segmentId: "m-done-g3", startMs: 166_200, speaker: "Priya Raman", excerpt: "Can we start the contract review while we wait for that report?" },
];

export const ANSWER = `The team agreed on two things:

- **Start the contract review** for the first two vendors [2]
- **Correct the retention clause** before anyone signs. The draft keeps data for ninety days, but the policy is thirty [1]

The fourth vendor asked for two more days, so its review waits. The portal outage was discussed separately [3].`;

export const change = (id: string, what: ProposedChange, rest: Partial<AssistantChange> = {}): AssistantChange => ({
  id,
  state: "proposed",
  canUndo: false,
  what,
  ...rest,
});

const summaryChange = (): ProposedChange => {
  const { overview, keyPoints, decisions, actions } = makeSummary();
  const before = { overview, keyPoints, decisions, actions };
  const after = {
    ...before,
    overview: overview.replace("went through", "reviewed").replace("have sent", "sent"),
    decisions: [...decisions, "Ask vendor three for the audit report again."],
  };
  return { kind: "summary", ...REVIEW, before, after };
};

/** More meetings than are shown at first. */
export const longPlan = (count: number): LibraryChange[] =>
  Array.from({ length: count }, (_, i) => ({
    meetingId: `m-many-${i}`,
    currentTitle: `Recording ${i + 1}`,
    currentFolder: null,
    newTitle: `Client call ${i + 1}`,
    newFolder: null,
  }));

const MEETING = { meetingId: "m-ready", title: "Weekly operations sync" };

/** One of every kind, by name. */
export const EVERY_CHANGE: Record<string, () => ProposedChange> = {
  library: () => ({ kind: "library", plan: makePlan() }),
  long: () => ({ kind: "library", plan: { changes: longPlan(24) } }),
  createFolder: () => ({ kind: "createFolder", name: "Client calls" }),
  renameFolder: () => ({ kind: "renameFolder", folderId: "f-hiring", currentName: "Hiring", newName: "People" }),
  deleteFolder: () => ({ kind: "deleteFolder", folderId: "f-hiring", name: "Hiring" }),
  summary: summaryChange,
  notes: () => ({ kind: "notes", ...REVIEW, spot: { kind: "end" }, before: "", markdown: "## Follow-up\n\n- Mark the retention clause\n- Ask for the **audit report**" }),
  notesReplace: () => ({ kind: "notes", ...REVIEW, spot: { kind: "replace", block: 0, text: "Ask Karthik about the clause" }, before: "Ask Karthik about the clause", markdown: "Ask Karthik about the retention clause before Friday." }),
  speaker: () => ({ kind: "speaker", ...REVIEW, speakerId: "m-review-s1", currentName: "Speaker 2", newName: "Anitha" }),
  mergeSpeakers: () => ({ kind: "mergeSpeakers", ...REVIEW, fromId: "m-review-s3", fromName: "Speaker 4", intoId: "m-review-s2", intoName: "Karthik S" }),
  passage: () => ({ kind: "passage", ...REVIEW, segmentId: "m-review-g1", startMs: 49_200, before: "Sure. Three vendors have send their security questionnaires.", after: "Sure. Three vendors have sent their security questionnaires." }),
  summarise: () => ({ kind: "summarise", meetings: [MEETING, { meetingId: "m-done", title: "Incident review" }] }),
  transcribeAgain: () => ({ kind: "transcribeAgain", meeting: MEETING }),
  deleteMeeting: () => ({ kind: "deleteMeeting", meeting: { meetingId: "m-silent", title: "Room test" } }),
  open: () => ({ kind: "open", place: { kind: "meeting", meeting: MEETING, part: "transcript", segmentId: null } }),
  record: () => ({ kind: "open", place: { kind: "recording" } }),
};

export function message(id: string, role: AssistantMessage["role"], text: string, rest: Partial<AssistantMessage> = {}): AssistantMessage {
  return { id, role, atMs: Date.now(), text, state: { kind: "done" }, sources: [], changes: [], selection: null, model: null, ...rest };
}

const ONE: AssistantScope = { kind: "meetings", ids: ["m-review"] };

export function talk(id: string, title: string, hoursAgo: number, messages: AssistantMessage[], scope: AssistantScope = ONE): Conversation {
  return { info: { id, title, scope, updatedAtMs: Date.now() - hoursAgo * HOUR }, messages };
}

const older = () => [
  // Yesterday around noon, at whatever time the tests run.
  talk("c-email", "Draft a follow-up email", new Date().getHours() + 12, [
    message("q-email", "person", "Draft a follow-up email"),
    message("a-email", "assistant", "Subject: Vendor onboarding, next steps\n\nHello everyone,\n\nThank you for today."),
  ]),
  talk("c-open", "What is still open across the client calls this quarter?", 24 * 5, [
    message("q-open", "person", "What is still open?"),
    message("a-open", "assistant", "Nothing was found about that."),
  ], { kind: "all" }),
  talk("c-old", "Tidy the folders", 24 * 45, [message("q-old", "person", "Tidy the folders"), message("a-old", "assistant", "Done.")], { kind: "all" }),
];

/** The newest conversation of a scenario. The others only have a history. */
function newest(scenario: string): Conversation[] {
  const asked = (text: string) => message("q-1", "person", text);
  switch (scenario) {
    case "assistant":
      return [talk("c-1", "What was decided?", 0, [asked("What was decided?"), message("a-1", "assistant", ANSWER, { sources: SOURCES })])];
    case "assistant-writing":
      return [talk("c-1", "What was decided?", 0, [asked("What was decided?"), message("a-1", "assistant", ANSWER.slice(0, 120), { state: { kind: "writing" } })])];
    case "assistant-failed":
      return [talk("c-1", "What was decided?", 0, [asked("What was decided?"), message("a-1", "assistant", "", { state: { kind: "failed", error: { code: "insufficient_memory", message: "There wasn't enough free memory to answer.", action: "Close other apps, or choose a smaller model in AI Models." } } })])];
    case "assistant-changes":
      return Object.entries(EVERY_CHANGE).map(([kind, make]) =>
        talk(`c-${kind}`, `Change: ${kind}`, 0, [asked("Please do this"), message(`a-${kind}`, "assistant", "This is what I would change.", { changes: [change(kind, make())] })]),
      ).concat(
        talk("c-all", "Tidy this meeting", 0, [
          asked("Fix the summary, name speaker 2 and add the follow-up to my notes"),
          message("a-all", "assistant", "This is what I would change.", { changes: ["summary", "speaker", "notes"].map((kind) => change(kind, (EVERY_CHANGE[kind] as () => ProposedChange)())) }),
        ]),
      );
    default:
      return [];
  }
}

export function makeAssistant(scenario: string) {
  const all = scenario.startsWith("assistant") && scenario !== "assistant-empty" ? [...newest(scenario), ...older()] : [];
  return {
    conversations: all,
    /** What each applied change needs to be undone. */
    undo: new Map<string, () => void>(),
    notesUndo: new Map<string, NotesUndo>(),
  };
}
