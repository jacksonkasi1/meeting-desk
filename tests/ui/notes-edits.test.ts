import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { notesText, toBlocks } from "@/lib/note-blocks";
import { applyNotesEdit, type NotesEdit, undoNotesEdit } from "@/stores/notes-edits";
import { useNotesStore } from "@/stores/notes";
import type { NotesUndo } from "@/types";
import { backend } from "./mock/backend";
import { doc, editor, lines, openNotes, page, press, write, choose } from "./notes-editor";

const ID = "m-review";
const p = (text: string) => ({ type: "paragraph", ...(text && { content: [{ type: "text", text }] }) });
const heading = (text: string) => ({ type: "heading", attrs: { level: 2 }, content: [{ type: "text", text }] });
const bullets = (...texts: string[]) => ({
  type: "bulletList",
  content: texts.map((text) => ({ type: "listItem", content: [p(text)] })),
});
const PLAN = () => doc(p("Intro"), heading("Key points"), bullets("one", "two"), p("Outro"));

const saved = () => backend.state.notes.get(ID);
const text = () => notesText(toBlocks(saved()));
const put = (node = PLAN()) => backend.state.notes.set(ID, node);
const apply = (edit: NotesEdit): Promise<NotesUndo> => applyNotesEdit(ID, edit);

beforeEach(() => void put());

it.each<[string, NotesEdit, string]>([
  ["at the end", { spot: { kind: "end" }, markdown: "Last" }, "Intro\n\nKey points\n\n- one\n- two\n\nOutro\n\nLast"],
  ["under a heading, into its list", { spot: { kind: "after", block: 1, text: "## Key points" }, markdown: "- zero" }, "Intro\n\nKey points\n\n- zero\n- one\n- two\n\nOutro"],
  ["after an entry of a list", { spot: { kind: "after", block: 2, text: "- one" }, markdown: "one and a half" }, "Intro\n\nKey points\n\n- one\n- one and a half\n- two\n\nOutro"],
  ["below a list, when it is no entry", { spot: { kind: "after", block: 2, text: "- one" }, markdown: "## More" }, "Intro\n\nKey points\n\n- one\n- two\n\nMore\n\nOutro"],
  ["instead of a paragraph", { spot: { kind: "replace", block: 0, text: "Intro" }, markdown: "**New** intro" }, "New intro\n\nKey points\n\n- one\n- two\n\nOutro"],
  ["instead of a heading, which stays one", { spot: { kind: "replace", block: 1, text: "## Key points" }, markdown: "Main points" }, "Intro\n\nMain points\n\n- one\n- two\n\nOutro"],
  ["instead of an entry", { spot: { kind: "replace", block: 3, text: "- two" }, markdown: "- 2\n- 3" }, "Intro\n\nKey points\n\n- one\n- 2\n- 3\n\nOutro"],
  ["by taking an entry away", { spot: { kind: "replace", block: 2, text: "- one" }, markdown: "" }, "Intro\n\nKey points\n\n- two\n\nOutro"],
  ["where a block has moved to", { spot: { kind: "replace", block: 0, text: "Outro" }, markdown: "The end" }, "Intro\n\nKey points\n\n- one\n- two\n\nThe end"],
  ["at the end, when nobody has written yet", { spot: { kind: "cursor" }, markdown: "Here" }, "Intro\n\nKey points\n\n- one\n- two\n\nOutro\n\nHere"],
])("changes closed notes %s, and undoes it", async (_, edit, expected) => {
  const undo = await apply(edit);
  expect(text()).toBe(expected);
  expect(undo.before).toEqual(PLAN());
  await undoNotesEdit(ID, undo);
  expect(saved()).toEqual(PLAN());
  // Closed notes do not stay in memory.
  await waitFor(() => expect(useNotesStore.getState().drafts).toEqual({}));
});

it("keeps the heading level and the tick of what it corrects", async () => {
  put(doc(heading("Plann"), { type: "taskList", content: [{ type: "taskItem", attrs: { checked: true }, content: [p("cal Priya")] }] }));
  await apply({ spot: { kind: "replace", block: 0, text: "## Plann" }, markdown: "Plan" });
  await apply({ spot: { kind: "replace", block: 1, text: "- [x] cal Priya" }, markdown: "- [ ] call Priya" });
  expect(saved()).toEqual(
    doc(heading("Plan"), { type: "taskList", content: [{ type: "taskItem", attrs: { checked: true }, content: [p("call Priya")] }] }),
  );
});

it("writes into empty notes", async () => {
  backend.state.notes.delete(ID);
  const undo = await apply({ spot: { kind: "end" }, markdown: "# Plan\n\n- [ ] one" });
  expect(text()).toBe("Plan\n\n[ ] one");
  expect(undo.before).toBeNull();
  await undoNotesEdit(ID, undo);
  expect(saved()).toBeUndefined();
});

it("does not replace what is no longer there", async () => {
  await expect(apply({ spot: { kind: "replace", block: 0, text: "Something else" }, markdown: "x" })).rejects.toMatchObject({
    message: "This part of your notes has changed since.",
  });
  await expect(apply({ spot: { kind: "selection" }, markdown: "x" })).rejects.toMatchObject({ code: "invalid_state" });
  expect(saved()).toEqual(PLAN());
});

it("refuses to undo over newer words", async () => {
  const undo = await apply({ spot: { kind: "end" }, markdown: "Last" });
  put(lines("Something newer"));
  await expect(undoNotesEdit(ID, undo)).rejects.toMatchObject({ code: "invalid_state" });
  expect(text()).toBe("Something newer");
});

it("changes open notes in one step that Command Z takes back", async () => {
  await openNotes("default", () => put());
  await write("My ");
  await act(async () => void (await apply({ spot: { kind: "after", block: 1, text: "## Key points" }, markdown: "- zero\n- half" })));
  expect(page().querySelectorAll("li")).toHaveLength(4);
  expect(page().querySelector(".note-new")).toHaveTextContent("zero");
  await press("z", { metaKey: true });
  expect(page().querySelectorAll("li")).toHaveLength(2);
  expect(page()).toHaveTextContent("My Intro");
});

it("replaces what was selected when it was asked, though more was written before it", async () => {
  await openNotes("default", () => put());
  await choose("Outro");
  await act(async () => page().blur());
  await act(async () => void editor().commands.insertContentAt(0, p("On top")));
  await act(async () => void (await apply({ spot: { kind: "selection" }, markdown: "*Goodbye*", before: "Outro" })));
  expect(text()).toBe("On top\n\nIntro\n\nKey points\n\n- one\n- two\n\nGoodbye");
});

it("tells the selection that was meant from a later one", async () => {
  await openNotes("default", () => put());
  for (const words of ["Outro", "Intro"]) {
    await choose(words);
    await act(async () => page().blur());
  }
  await act(async () => void (await apply({ spot: { kind: "selection" }, markdown: "End", before: "Outro" })));
  expect(text()).toMatch(/^Intro[^]*End$/);
});

it("writes where the cursor was left", async () => {
  await openNotes("default", () => put());
  await choose("two");
  await act(async () => {
    editor().commands.setTextSelection(editor().state.selection.to);
    page().blur();
  });
  await act(async () => void (await apply({ spot: { kind: "cursor" }, markdown: "and more" })));
  expect(text()).toContain("- two and more");
  expect(screen.queryByRole("alert")).toBeNull();
});
