import type { AppError, LibraryPlan, MeetingSummary, Summary, SummaryState } from "@/types";
import { at } from "./meetings";

export const makeSummary = (rest: Partial<Summary> = {}): Summary => ({
  overview:
    "The team went through the vendor list. Three of four vendors have sent their security questionnaires, and the contract review can start for the first two. Nothing is signed until the retention clause is corrected.",
  keyPoints: [
    "The fourth vendor asked for two more days.",
    "மூன்றாவது விற்பனையாளரின் தணிக்கை அறிக்கை இன்னும் வரவில்லை.",
    "The draft contract keeps data for ninety days, but the policy is thirty. Changing that after signing would mean a new round of approvals on both sides.",
  ],
  decisions: ["Start the contract review for the first two vendors.", "Correct the retention clause before anyone signs."],
  actions: [
    { text: "Send the draft to the legal team this afternoon.", owner: "Speaker 4" },
    { text: "Mark the retention clause in the draft and share the vendor's reply.", owner: "Karthik S" },
    { text: "Check the numbers for March again.", owner: null },
  ],
  atMs: at(0, 1, 30),
  model: { id: "gemma-4-12b", name: "Gemma 4 12B" },
  outdated: false,
  ...rest,
});

const FAILED: AppError = {
  code: "insufficient_memory",
  message: "There wasn't enough free memory to write the summary.",
  action: "Close other apps, or choose a smaller model in AI Models.",
};

const of = (state: SummaryState, summary: Summary | null = null): MeetingSummary => ({
  meetingId: "m-review",
  state,
  summary,
});
const IDLE: SummaryState = { kind: "idle" };

/** The summary of the vendor review in each scenario; elsewhere there is none. */
export const SUMMARIES: Record<string, () => MeetingSummary> = {
  summary: () => of(IDLE, makeSummary()),
  "summary-short": () => of(IDLE, makeSummary({ keyPoints: [], decisions: [], actions: [] })),
  "summary-outdated": () => of(IDLE, makeSummary({ outdated: true })),
  "summary-rewriting": () => of({ kind: "writing", progress: 0.35 }, makeSummary({ outdated: true })),
  "summary-waiting": () => of({ kind: "waiting" }),
  "summary-writing": () => of({ kind: "writing", progress: 0.62 }),
  "summary-failed": () => of({ kind: "failed", error: FAILED }),
};

export const makePlan = (): LibraryPlan => ({
  changes: [
    { meetingId: "m-ready", currentTitle: "Weekly operations sync", currentFolder: null, newTitle: "Branch opening and audit dates", newFolder: "Operations" },
    { meetingId: "m-failed", currentTitle: "Customer interview, Coimbatore branch", currentFolder: null, newTitle: null, newFolder: "Client calls" },
    { meetingId: "m-review", currentTitle: "Vendor onboarding review", currentFolder: "Risk committee", newTitle: null, newFolder: "hiring" },
    { meetingId: "m-done", currentTitle: "Incident review", currentFolder: null, newTitle: "Portal outage review", newFolder: null },
    // Changes nothing, so it is not worth showing.
    { meetingId: "m-stuck", currentTitle: "Legal briefing", currentFolder: null, newTitle: "Legal briefing", newFolder: null },
  ],
});
