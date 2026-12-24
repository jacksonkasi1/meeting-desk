import type { NoteNode } from "@/lib/note-blocks";
import type { MeetingSummary, Summary, SummaryContent, SummaryDocument, SummaryVersion } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { found } from "./fail";
import type { State } from "./state";

interface Text {
  /** The summary this text says. Another one means that it was written anew. */
  of: Summary;
  doc: NoteNode;
  edited: boolean;
  revision: number;
  versions: (SummaryVersion & { doc: NoteNode })[];
}
const texts = new WeakMap<State, Map<string, Text>>();
let count = 1;

const words = (text: string): NoteNode[] => [{ type: "text", text }];
const paragraph = (text: string): NoteNode => ({ type: "paragraph", content: words(text) });
const plain = (node: NoteNode): string => node.text ?? node.content?.map(plain).join("") ?? "";

function section(title: string, lines: string[], tasks = false): NoteNode[] {
  if (lines.length === 0) return [];
  const item = (line: string): NoteNode => ({
    type: tasks ? "taskItem" : "listItem",
    ...(tasks && { attrs: { checked: false } }),
    content: [paragraph(line)],
  });
  return [
    { type: "heading", attrs: { level: 2 }, content: words(title) },
    { type: tasks ? "taskList" : "bulletList", content: lines.map(item) },
  ];
}

export function documentOf({ overview, keyPoints, decisions, actions }: SummaryContent): NoteNode {
  const toDos = actions.map(({ text, owner }) => (owner ? `${text} (${owner})` : text));
  const blocks = [
    ...overview.split("\n").filter((line) => line.trim()).map(paragraph),
    ...section("Key points", keyPoints),
    ...section("Decisions", decisions),
    ...section("To-dos", toDos, true),
  ];
  return { type: "doc", content: blocks };
}

function contentOf(doc: NoteNode): SummaryContent {
  const content: SummaryContent = { overview: "", keyPoints: [], decisions: [], actions: [] };
  let at = "";
  for (const block of doc.content ?? []) {
    if (block.type === "heading" && block.attrs?.level === 2) at = plain(block);
    else if (block.type === "taskList") content.actions = (block.content ?? []).map((i) => ({ text: plain(i), owner: null }));
    else if (at === "Key points") content.keyPoints.push(...(block.content ?? []).map(plain));
    else if (at === "Decisions") content.decisions.push(...(block.content ?? []).map(plain));
    else content.overview = [content.overview, plain(block)].filter(Boolean).join("\n");
  }
  return content;
}

const asVersion = ({ doc, edited, of }: Text) => ({
  id: count++,
  atMs: of.atMs,
  edited,
  opening: plain(doc.content?.[0] ?? doc).slice(0, 90),
  doc,
});

function textOf(state: State, meetingId: string): Text | undefined {
  const summary = state.summaries.get(meetingId)?.summary;
  const all = texts.get(state) ?? new Map<string, Text>();
  texts.set(state, all);
  const known = all.get(meetingId);
  if (!summary || known?.of === summary) return summary ? known : undefined;
  const versions = known ? [asVersion(known), ...known.versions] : [];
  const text: Text = { of: summary, doc: documentOf(summary), edited: false, revision: (known?.revision ?? 0) + 1, versions };
  all.set(meetingId, text);
  return text;
}

function answer(state: State, meetingId: string): SummaryDocument {
  const text = textOf(state, meetingId);
  if (!text) return { meetingId, doc: null, edited: false, revision: 0, versions: [] };
  const versions = text.versions.map(({ id, atMs, edited, opening }) => ({ id, atMs, edited, opening }));
  return { meetingId, doc: structuredClone(text.doc), edited: text.edited, revision: text.revision, versions };
}

/** Shows a text as the summary of its meeting. */
function put(state: State, meetingId: string, text: Text, next: Partial<Text>): void {
  Object.assign(text, next, { revision: text.revision + 1 });
  text.of = { ...text.of, ...contentOf(text.doc) };
  const known = state.summaries.get(meetingId) as MeetingSummary;
  state.summaries.set(meetingId, { ...known, summary: text.of });
}

export const summaryTextCommands: Commands = {
  get_summary_document: (state, { meetingId }) => answer(state, meetingId),
  save_summary_document: (state, { meetingId, doc, revision }) => {
    const text = found(textOf(state, meetingId));
    const next = structuredClone(doc ?? { type: "doc", content: [] }) as NoteNode;
    const replaced = revision !== text.revision;
    if (replaced) text.versions.unshift(asVersion({ ...text, doc: next, edited: true }));
    else put(state, meetingId, text, { doc: next, edited: true, versions: text.edited ? text.versions : [asVersion(text), ...text.versions] });
    bus.emit("summaries-changed");
    return { revision: text.revision, replaced };
  },
  summary_version: (state, { meetingId, id }) =>
    structuredClone(found(textOf(state, meetingId)?.versions.find((v) => v.id === id)).doc),
  restore_summary_version: (state, { meetingId, id }) => {
    const text = found(textOf(state, meetingId));
    const version = found(text.versions.find((v) => v.id === id));
    const versions = [asVersion(text), ...text.versions.filter((v) => v !== version)];
    put(state, meetingId, text, { doc: version.doc, edited: version.edited, versions });
    bus.emit("summaries-changed");
    return answer(state, meetingId);
  },
  preview_summary: (_, { after }) => documentOf(after),
};
