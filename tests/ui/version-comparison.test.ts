import { getSchema } from "@tiptap/react";
import { expect, it } from "vitest";
import { extensionsFor } from "@/features/notes/editor/extensions";
import { isComparable } from "@/features/notes/versions/comparison";
import type { NoteNode } from "@/lib/note-blocks";
import { quickKey } from "@/stores/texts";

const schema = getSchema(extensionsFor(quickKey("q")));
const line = (text: string): NoteNode => ({ type: "paragraph", content: [{ type: "text", text }] });
const doc = (...content: NoteNode[]) => schema.nodeFromJSON({ type: "doc", content });

it("marks what differs between texts that are alike", () => {
  expect(isComparable(doc(line("One"), line("Two")), doc(line("One"), line("Three")))).toBe(true);
  expect(isComparable(doc(line("One"), line("Two")), doc(line("One")))).toBe(true);
});

it("shows a text as it was when hardly anything is the same", () => {
  expect(isComparable(doc(line("One")), doc(line("Written anew"), line("from the start")))).toBe(false);
});

it("shows a text as it was when a picture or a file comes or goes", () => {
  const file: NoteNode = { type: "file", attrs: { id: "f", name: "a.pdf", bytes: 1 } };
  const long = line("The same long line in both of them");
  expect(isComparable(doc(long), doc(long, file))).toBe(false);
  expect(isComparable(doc(long, file), doc(long))).toBe(false);
  expect(isComparable(doc(long, file, line("One")), doc(long, file, line("Two")))).toBe(true);
});
