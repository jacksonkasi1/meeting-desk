import { act, screen, waitFor, within } from "@testing-library/react";
import type { Editor } from "@tiptap/react";
import { expect, it, vi } from "vitest";
import { openAssistant } from "@/stores/assistant";
import { useAssistant } from "@/stores/assistant-state";
import { backend } from "./mock/backend";
import { setSummary } from "./mock/commands-summary";
import { makeSummary } from "./mock/summaries";
import { button, choose, editor, openNotes, press, TITLE, write } from "./notes-editor";
import { renderApp } from "./render-app";

const tools = () => within(screen.getByRole("group", { name: "Text tools" }));
const suggestion = () => screen.findByRole("region", { name: "Suggested change" });
const summaryBox = () => screen.findByRole("textbox", { name: "Summary" });
const summaryEditor = async () => ((await summaryBox()) as HTMLElement & { editor: Editor }).editor;
const saved = () => backend.called("save_summary_document");

async function openSummary() {
  const user = await renderApp("summary");
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await summaryBox();
  return user;
}
/** Writes at the end of the first line. */
async function add(words: string) {
  const it = await summaryEditor();
  await act(async () => void it.chain().focus().insertContentAt(it.state.doc.child(0).nodeSize - 1, words).run());
}

it("shows no bar until one is asked for, and remembers it", async () => {
  const user = await openNotes("notes");
  expect(screen.queryByRole("toolbar", { name: "Formatting" })).toBeNull();
  await user.click(tools().getByRole("button", { name: "Formatting" }));
  expect(screen.getByRole("toolbar", { name: "Formatting" })).toBeVisible();
  expect(localStorage.getItem("writing-tools")).toBe("format");
  await user.click(tools().getByRole("button", { name: "Formatting" }));
  expect(screen.queryByRole("toolbar", { name: "Formatting" })).toBeNull();
});

it("formats with the bar", async () => {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Formatting" }));
  const bar = within(screen.getByRole("toolbar", { name: "Formatting" }));
  await choose("retention clause");
  expect(bar.getByRole("button", { name: "Bold" })).toHaveAttribute("aria-pressed", "true");
  await user.click(bar.getByRole("button", { name: "Bold" }));
  expect(editor().isActive("bold")).toBe(false);
  await user.click(bar.getByRole("button", { name: "Checklist" }));
  expect(editor().isActive("taskList")).toBe(true);
  expect(bar.getByRole("button", { name: "Outdent" })).toBeEnabled();
});

it("copies My notes", async () => {
  const user = await openNotes("notes");
  const spy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  await user.click(tools().getByRole("button", { name: "Copy" }));
  await waitFor(() => expect(String(spy.mock.calls[0]?.[0])).toContain("Ask Karthik about the retention clause"));
  spy.mockRestore();
});

it("shows a transform in the text, and changes nothing before Apply", async () => {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  const before = editor().getJSON();
  await choose("Ask Karthik about the");
  await user.click(button("Polish"));
  const box = within(await suggestion());
  expect(backend.called("ask_assistant")[0]).toMatchObject({
    ask: { text: "Polish this", focus: { part: "notes", selection: { text: "Ask Karthik about the" } } },
  });
  await waitFor(() => expect(document.querySelector(".note-proposed")).toHaveTextContent("Kindly: Ask Karthik"));
  expect(document.querySelector(".note-old")).toHaveTextContent("Ask Karthik");
  expect(editor().getJSON()).toEqual(before);
  // It is the one Assistant, which stays closed.
  expect(useAssistant.getState().open).toBe(false);

  await user.click(box.getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(editor().getText()).toContain("Kindly: Ask Karthik"));
  expect(document.querySelector(".note-proposed")).toBeNull();
  await user.click(within(await suggestion()).getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(editor().getJSON()).toEqual(before));
});

it("leaves the text alone when a transform is rejected", async () => {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  const before = editor().getJSON();
  await choose("Ask Karthik about the");
  await user.click(button("Polish"));
  await user.click(within(await suggestion()).getByRole("button", { name: "Reject" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Suggested change" })).toBeNull());
  expect(document.querySelector(".note-old")).toBeNull();
  expect(editor().getJSON()).toEqual(before);
});

it("turns lines into a checklist without the Assistant", async () => {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  await choose("Ask Karthik about the");
  await user.click(button("Other suggestions"));
  await user.click(button("As a checklist"));
  expect(editor().state.doc.child(0).type.name).toBe("paragraph");
  await user.click(within(await suggestion()).getByRole("button", { name: "Apply" }));
  expect(editor().state.doc.child(0).type.name).toBe("taskList");
  expect(backend.called("ask_assistant")).toHaveLength(0);
  await user.click(within(await suggestion()).getByRole("button", { name: "Undo" }));
  expect(editor().state.doc.child(0).type.name).toBe("paragraph");
});

it("saves a summary that a person changes, and brings the written one back", async () => {
  const user = await openSummary();
  expect(tools().queryByRole("button", { name: "Earlier summaries" })).toBeNull();
  await add(" Changed by me.");
  await waitFor(() => expect(saved()).toHaveLength(1));
  expect(saved()[0]).toMatchObject({ meetingId: "m-review" });
  expect(await screen.findByText(/^Edited by you/)).toBeVisible();

  await user.click(await tools().findByRole("button", { name: "Earlier summaries" }));
  await user.click(await screen.findByText(/^As written/));
  await user.click(await screen.findByRole("button", { name: "Bring back" }));
  const it = await summaryEditor();
  await waitFor(() => expect(it.getText()).not.toContain("Changed by me."));
  expect(saved()).toHaveLength(1);
});

it("saves a summary that nobody changed never", async () => {
  await openSummary();
  await act(() => new Promise((done) => setTimeout(done, 600)));
  expect(saved()).toHaveLength(0);
});

it("shows a summary that was written anew, and keeps the edited one", async () => {
  await openSummary();
  await add(" Changed by me.");
  await waitFor(() => expect(saved()).toHaveLength(1));
  await act(async () => setSummary(backend.state, "m-review", { summary: makeSummary({ overview: "Something new." }) }));
  const it = await summaryEditor();
  await waitFor(() => expect(it.getText()).toContain("Something new."));
  expect(it.getText()).not.toContain("Changed by me.");
  expect(await tools().findByRole("button", { name: "Earlier summaries" })).toBeVisible();
});

it("keeps what was being written when a new summary arrives", async () => {
  await openSummary();
  await add(" Not saved yet.");
  await act(async () => setSummary(backend.state, "m-review", { summary: makeSummary({ overview: "Something new." }) }));
  const it = await summaryEditor();
  await waitFor(() => expect(it.getText()).toContain("Something new."));
  expect(JSON.stringify(saved())).toContain("Not saved yet.");
});

it("changes a summary only after Apply, and undoes it", async () => {
  const user = await openSummary();
  const it = await summaryEditor();
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  await user.click(button("Polish"));
  const box = within(await suggestion());
  await waitFor(() => expect(document.querySelector(".note-proposed")).toHaveTextContent("The team reviewed"));
  expect(it.getText()).toContain("The team went through");
  await user.click(box.getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(it.getText()).toContain("The team reviewed"));
  expect(it.getText()).not.toContain("The team went through");
  await user.click(await within(await suggestion()).findByRole("button", { name: "Undo" }));
  await waitFor(() => expect(it.getText()).toContain("The team went through"));
  expect(saved()).toHaveLength(0);
});

it("takes no pictures into a summary", async () => {
  await openSummary();
  expect((await summaryEditor()).schema.nodes.picture).toBeUndefined();
});

it("keeps ⌘Z for the text", async () => {
  await openNotes();
  await write("x");
  await press("z", { metaKey: true });
  expect(editor().getText()).not.toMatch(/^x/);
});

it("shows a change in the page or in the Assistant, not in both", async () => {
  const user = await openNotes("notes");
  await user.click(tools().getByRole("button", { name: "Transforms" }));
  await choose("Ask Karthik about the");
  await user.click(button("Polish"));
  await suggestion();
  // Only the decision stands over the text.
  expect(screen.queryByRole("group", { name: "Text tools" })).toBeNull();

  act(() => openAssistant());
  const pane = within(await screen.findByRole("complementary", { name: "Assistant" }));
  expect(await pane.findByText(/^Suggested change to my notes/)).toHaveTextContent("Suggested change to my notes, 1 line");
  expect(pane.queryByRole("button", { name: "Apply" })).toBeNull();
  const reveal = vi.spyOn(Element.prototype, "scrollIntoView");
  await user.click(pane.getByRole("button", { name: "Show" }));
  expect(reveal).toHaveBeenCalled();
  reveal.mockRestore();

  await user.click(screen.getByRole("tab", { name: "Transcript" }));
  expect(await pane.findByRole("button", { name: "Apply" })).toBeVisible();
  await user.click(screen.getByRole("tab", { name: "My notes" }));
  await user.click(within(await suggestion()).getByRole("button", { name: "Apply" }));
  expect(await screen.findByRole("group", { name: "Text tools" })).toBeVisible();
});
