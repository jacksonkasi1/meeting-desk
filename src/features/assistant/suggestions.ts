import {
  CircleHelp,
  ClockFading,
  FolderPlus,
  Gavel,
  Languages,
  Lightbulb,
  ListChecks,
  type LucideIcon,
  Mail,
  Minimize2,
  PencilLine,
  Text,
  Type,
} from "lucide-react";
import type { Quote } from "@/stores/assistant-state";
import type { AssistantScope } from "@/types";

export interface Suggestion {
  icon: LucideIcon;
  /** Asked exactly as it reads. */
  text: string;
}

const EXPLAIN = { icon: Lightbulb, text: "Explain this" };
const OPEN_POINTS = { icon: CircleHelp, text: "What is still open?" };
const DECIDED = { icon: Gavel, text: "What was decided?" };

const ABOUT_WORDS: Suggestion[] = [
  { icon: PencilLine, text: "Improve the wording" },
  { icon: Minimize2, text: "Make it shorter" },
  EXPLAIN,
];
/** What was said is not reworded. */
const ABOUT_PASSAGE: Suggestion[] = [
  EXPLAIN,
  { icon: ListChecks, text: "List the action items in this" },
  { icon: PencilLine, text: "Correct mistakes in this passage" },
];
const ABOUT_MEETING: Suggestion[] = [
  DECIDED,
  { icon: ListChecks, text: "List the action items" },
  { icon: Mail, text: "Draft a follow-up email" },
  OPEN_POINTS,
];
const WHILE_RECORDING: Suggestion[] = [
  { icon: ClockFading, text: "What did I miss?" },
  { icon: Text, text: "Summarise the discussion so far" },
  { icon: ListChecks, text: "What are the pending action items?" },
  { icon: Languages, text: "Translate the last discussion into Tamil" },
];
const ABOUT_SEVERAL: Suggestion[] = [
  DECIDED,
  OPEN_POINTS,
  { icon: Type, text: "Give every meeting a clear title" },
];
const ABOUT_ALL: Suggestion[] = [
  { icon: Gavel, text: "What was decided this week?" },
  OPEN_POINTS,
  { icon: Type, text: "Give every meeting a clear title" },
  { icon: FolderPlus, text: "Make a folder for each project" },
];

/** What fits what a person has in front of them. */
export function suggestionsFor(scope: AssistantScope, quote: Quote | null, recordedId: string | null) {
  if (quote) {
    const suggestions = quote.part === "transcript" ? ABOUT_PASSAGE : ABOUT_WORDS;
    return { title: "Ask about the selected text", suggestions };
  }
  if (scope.kind === "all") return { title: "Ask about your meetings, or anything else", suggestions: ABOUT_ALL };
  if (scope.kind === "meetings" && scope.ids.length === 1) {
    return { title: "Ask about this meeting", suggestions: scope.ids[0] === recordedId ? WHILE_RECORDING : ABOUT_MEETING };
  }
  return { title: "Ask about these meetings", suggestions: ABOUT_SEVERAL };
}
