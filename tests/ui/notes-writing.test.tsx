import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { notesText, toBlocks } from "@/lib/note-blocks";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { backend } from "./mock/backend";
import { makeNotes } from "./mock/notes";
import { button, choose, doc, editor, lines, openNotes, page, paste, press, write } from "./notes-editor";

const kinds = () => editor().state.doc.children.map((node) => node.type.name);
const html = () => page().innerHTML;
const saved = () => backend.state.notes.get("m-review");

it.each([
  ["# Title", "h1", "Title"],
  ["## Heading", "h2", "Heading"],
  ["### Small", "h3", "Small"],
  ["- point", "ul > li", "point"],
  ["1. first", "ol > li", "first"],
  ["[] call", "ul[data-type=taskList] > li", "call"],
  ["> said", "blockquote", "said"],
  ["**bold** ", "strong", "bold"],
  ["*slanted* ", "em", "slanted"],
  ["~~gone~~ ", "s", "gone"],
  ["`code` ", "code", "code"],
])("turns %s into what it stands for", async (typed, element, text) => {
  await openNotes();
  await write(typed);
  expect(page().querySelector(element)?.textContent).toContain(text);
  expect(page().textContent).not.toMatch(/[#*~`>]|^- |\[\]/);
});

it("makes a divider, and goes on below it", async () => {
  await openNotes();
  await write("Above\n---Below");
  expect(kinds()).toEqual(["paragraph", "horizontalRule", "paragraph"]);
  expect(page()).toHaveTextContent("AboveBelow");
});

it("continues a list, moves its entries in and out, and ends it on an empty line", async () => {
  await openNotes();
  await write("- one\ntwo");
  await press("Tab");
  expect(page().querySelector("ul ul")).toHaveTextContent("two");
  await press("Tab", { shiftKey: true });
  expect(page().querySelector("ul ul")).toBeNull();
  await write("\n\nafter");
  expect(kinds().slice(0, 2)).toEqual(["bulletList", "paragraph"]);
  expect(page().querySelector("ul + p")).toHaveTextContent("after");
});

it("ticks an entry of a checklist", async () => {
  const user = await openNotes();
  await write("[] call Priya");
  await user.click(screen.getByRole("checkbox", { name: "Done: call Priya" }));
  await waitFor(() => expect(saved()?.content?.[0]?.content?.[0]?.attrs).toEqual({ checked: true }));
});

it.each([
  ["b", {}, "strong"],
  ["i", {}, "em"],
  ["u", {}, "u"],
  ["x", { shiftKey: true }, "s"],
])("formats the selected words with Command %s, and does nothing else", async (key, more, element) => {
  await openNotes();
  await write("some words");
  await choose("words");
  const sidebar = document.querySelector("nav")?.className;
  await press(key, { metaKey: true, ...more });
  expect(page().querySelector(element)).toHaveTextContent("words");
  expect(document.querySelector("nav")?.className).toBe(sidebar);
});

it("shows the tools only for selected words", async () => {
  const user = await openNotes();
  expect(screen.queryByRole("toolbar", { name: "Format" })).toBeNull();
  await write("some words");
  expect(screen.queryByRole("toolbar", { name: "Format" })).toBeNull();
  await choose("words");
  expect(await screen.findByRole("toolbar", { name: "Format" })).toBeVisible();
  await user.click(button("Bold"));
  expect(button("Bold")).toHaveAttribute("aria-pressed", "true");
  await user.click(button("Style: Text"));
  await user.click(screen.getByRole("option", { name: "Checklist" }));
  expect(kinds()[0]).toBe("taskList");
  await user.click(button("Style: Checklist"));
  await user.click(screen.getByRole("option", { name: "Heading" }));
  expect(kinds()[0]).toBe("heading");
});

it("asks the Assistant about the selected words", async () => {
  const user = await openNotes();
  await write("some words");
  await choose("words");
  expect(useAssistantFocus.getState().focus).toMatchObject({
    meetingId: "m-review",
    part: "notes",
    notesBlock: 0,
    selection: { text: "words", segmentIds: [] },
  });
  await user.click(await screen.findByRole("button", { name: "Ask AI" }));
  expect(await screen.findByRole("complementary", { name: /assistant/i })).toBeVisible();
});

it("inserts from the menu that a slash opens", async () => {
  await openNotes();
  await write("/");
  expect(await screen.findByRole("listbox", { name: "Insert" })).toBeVisible();
  await write("num");
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Numbered list⇧⌘7"]);
  await press("Enter");
  await write("first");
  expect(page().querySelector("ol > li")).toHaveTextContent("first");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(page().textContent).toBe("first");
});

it("offers the menu with a button on an empty line, and leaves no slash behind", async () => {
  await openNotes();
  await act(async () => void editor().commands.focus());
  fireEvent.click(await screen.findByRole("button", { name: "Insert" }));
  expect(await screen.findByRole("listbox", { name: "Insert" })).toBeVisible();
  await press("ArrowDown");
  await press("Escape");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(page().textContent).toBe("");
});

it("does not take a slash within words for the menu", async () => {
  await openNotes();
  await write("and/or");
  expect(screen.queryByRole("listbox")).toBeNull();
});

it("makes links of plain addresses, which only the app can open", async () => {
  await openNotes();
  await write("See https://a.example/x");
  expect(page().querySelector("a")).toBeNull();
  await write(", or javascript:alert(1) now");
  const link = page().querySelector("a") as HTMLElement;
  expect(link).toHaveTextContent("https://a.example/x");
  expect(link).not.toHaveAttribute("href");
  expect(page().querySelectorAll("a")).toHaveLength(1);
  fireEvent.click(link);
  expect(backend.called("open_link")).toHaveLength(0);
  fireEvent.click(link, { metaKey: true });
  expect(backend.called("open_link")).toEqual([{ url: "https://a.example/x" }]);
});

it("links the selected words, and changes and removes the link", async () => {
  const user = await openNotes();
  await write("the policy page");
  await choose("policy");
  await press("k", { metaKey: true });
  const address = screen.getByRole("textbox", { name: "Address" });
  await user.type(address, "not one{Enter}");
  expect(screen.getByRole("alert")).toHaveTextContent("Type a web or email address");
  await user.clear(address);
  await user.type(address, "a.example/policy{Enter}");
  expect(page().querySelector("a")).toHaveTextContent("policy");
  expect(page().querySelector("a")).toHaveAttribute("data-href", "https://a.example/policy");
  await act(async () => void editor().commands.setTextSelection(7));
  await user.click(await screen.findByRole("button", { name: "a.example/policy" }));
  expect(backend.called("open_link")).toEqual([{ url: "https://a.example/policy" }]);
  await user.click(button("Remove link"));
  expect(page().querySelector("a")).toBeNull();
  expect(page()).toHaveTextContent("the policy page");
});

it("links the selected words to a pasted address", async () => {
  await openNotes();
  await write("the policy page");
  await choose("policy");
  await paste({ "text/plain": "https://a.example/p" });
  expect(page().querySelector("a")).toHaveTextContent("policy");
});

it("reads pasted Markdown", async () => {
  await openNotes();
  await paste({ "text/plain": "## Plan\n\n- one\n- **two**\n\n- [x] done\n\n[site](https://a.example) [bad](javascript:alert(1))" });
  expect(kinds()).toEqual(expect.arrayContaining(["heading", "bulletList", "taskList"]));
  expect(page().querySelector("strong")).toHaveTextContent("two");
  expect(page().querySelectorAll("a")).toHaveLength(1);
});

it("keeps of pasted rich text only what notes know", async () => {
  await openNotes();
  await paste({
    "text/html": `<b id="docs-internal-guid-1" style="font-weight:normal"><h2 style="color:red" onclick="x()">Plan</h2><p>With <strong>weight</strong> <a href="javascript:x()">bad</a> <a href="https://a.example">good</a><img src="https://a.example/x.png"></p><table><tr><td>Cell</td></tr></table><div data-note="picture" data-id="p-9" data-meeting="m-done"></div></b>`,
    "text/plain": "Plan",
  });
  expect(html()).not.toMatch(/img|red|onclick|table|p-9|javascript/);
  expect(page().querySelectorAll("a")).toHaveLength(1);
  expect(page().querySelector("p")).toHaveTextContent("With weight bad good");
  await waitFor(() => expect(notesText(toBlocks(saved()))).toContain("Cell"));
});

it("copies links with their address, for other apps", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("x")));
  await write("https://a.example ");
  const { dom } = editor().view.serializeForClipboard(editor().state.doc.slice(0));
  expect(dom.querySelector("a")?.getAttribute("href")).toBe("https://a.example");
});

it("undoes and repeats, also after a look at the transcript", async () => {
  const user = await openNotes();
  await write("First");
  await user.click(screen.getByRole("tab", { name: "Transcript" }));
  await user.click(screen.getByRole("tab", { name: "My thoughts" }));
  await press("z", { metaKey: true });
  expect(page().textContent).toBe("");
  await press("z", { metaKey: true, shiftKey: true });
  expect(page().textContent).toBe("First");
  expect(backend.called("undo_edit")).toHaveLength(0);
});

it("saves only what the store takes", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", makeNotes()));
  await write(" ");
  await waitFor(() => expect(backend.called("save_notes_document")).toHaveLength(1));
  const all = JSON.stringify(saved());
  expect(all).not.toMatch(/"(language|class|target|rel|title|type)":null/);
  expect(saved()?.content?.slice(1, 6)).toEqual(makeNotes().content?.slice(1, 6));
});

it("saves nothing when everything was deleted", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", doc(...(lines("Gone").content ?? []))));
  await act(async () => void editor().commands.clearContent(true));
  await waitFor(() => expect(backend.called("save_notes_document")[0]).toEqual({ meetingId: "m-review", doc: null }));
});

it("offers the toolbar for everything at once", async () => {
  await openNotes();
  await write("All of it");
  await act(async () => void editor().commands.selectAll());
  expect(await screen.findByRole("toolbar", { name: "Format" })).toBeVisible();
});
