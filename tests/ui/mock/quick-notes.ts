import type { NoteNode } from "@/lib/note-blocks";
import type { QuickDesk } from "@/types";
import { line, nodeOf, PICTURE } from "./notes";

export interface MockNote {
  id: string;
  doc: NoteNode | null;
  updatedAtMs: number;
  meetingId: string | null;
  revision: number;
  deleted: boolean;
  versions: { version: number; savedAtMs: number; doc: NoteNode | null }[];
}

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** Its words, one line for each block with some. */
export function textOf(node: NoteNode | null): string {
  if (!node) return "";
  if (node.type === "text") return node.text ?? "";
  const inline = node.content?.some(({ type }) => type === "text");
  return (node.content ?? []).map(textOf).join(inline ? "" : "\n");
}

const doc = (...content: NoteNode[]): NoteNode => ({ type: "doc", content });
const heading = (text: string): NoteNode => ({ type: "heading", attrs: { level: 2 }, content: [{ type: "text", text }] });
const task = (checked: boolean, text: string): NoteNode => ({ type: "taskItem", attrs: { checked }, content: [line(text)] });

const note = (id: string, ago: number, content: NoteNode, more: Partial<MockNote> = {}): MockNote => ({
  id,
  doc: content,
  updatedAtMs: Date.now() - ago,
  meetingId: null,
  revision: 3,
  deleted: false,
  versions: [],
  ...more,
});

const makeQuickNotes = (): MockNote[] => [
  note(
    "q-vendor",
    2 * MINUTE,
    doc(
      heading("Vendor call"),
      line("Ask who keeps the audit logs, and for how long."),
      { type: "taskList", content: [task(true, "Send the draft contract"), task(false, "Book the follow-up with legal")] },
      line("The offer is on their site, but the price is not."),
      nodeOf(PICTURE),
    ),
    {
      meetingId: "m-review",
      versions: [
        { version: 2, savedAtMs: Date.now() - 20 * MINUTE, doc: doc(heading("Vendor call"), line("Ask who keeps the logs.")) },
        { version: 1, savedAtMs: Date.now() - 45 * MINUTE, doc: doc(line("Vendor")) },
      ],
    },
  ),
  note("q-train", 50 * MINUTE, doc(line("Train at 18:40 from platform 6"), line("Seat 21, near the window."))),
  note("q-books", DAY, doc(line("Books to read"), line("Something short about contracts."))),
  note("q-tamil", 3 * DAY, doc(line("நாளை மீண்டும் பேசலாம்"), line("Karthik calls at ten."))),
];

/** `wanted` is what another window asked for. */
export function makeQuick(filled: boolean) {
  return {
    notes: filled ? makeQuickNotes() : [],
    desk: {
      open: filled ? ["q-vendor", "q-train"] : [],
      current: filled ? "q-vendor" : null,
      listOpen: false,
      formatting: true,
      transforms: false,
      textSize: 1,
      large: null,
    } as QuickDesk,
    wanted: null as string | null,
  };
}
