import { act, fireEvent, screen } from "@testing-library/react";
import type { Editor } from "@tiptap/react";
import type { NoteNode } from "@/lib/note-blocks";
// Loaded here, so that no test waits for it.
import "@/features/notes/editor/notes-editor";
import "@/features/notes/editor/notes-edit";
import { line } from "./mock/notes";
import { button, renderApp } from "./render-app";
import type { Scenario } from "./mock/state";

// The panels beside the words hide when these are out of sight.
Element.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 720);
Range.prototype.getBoundingClientRect = () => new DOMRect(100, 100, 40, 20);
Range.prototype.getClientRects = () =>
  Object.assign([new DOMRect(100, 100, 40, 20)], { item: () => null }) as unknown as DOMRectList;

export const TITLE = "Vendor onboarding review";

export const page = () => screen.getByRole("textbox", { name: "My thoughts" });
/** Tiptap keeps the editor on its element for tests. */
export const editor = () => (page() as HTMLElement & { editor: Editor }).editor;
export const doc = (...content: NoteNode[]): NoteNode => ({ type: "doc", content });
export const lines = (...texts: string[]): NoteNode => doc(...texts.map((text) => (text ? line(text) : { type: "paragraph" })));

/** Types letter by letter, as the browser would hand it to the editor. "\n" is Return. */
export const write = (text: string) =>
  act(async () => {
    const { view } = editor();
    if (!editor().isFocused) view.dom.focus();
    for (const letter of text) {
      if (letter === "\n") {
        fireEvent.keyDown(view.dom, { key: "Enter" });
        continue;
      }
      const { from, to } = view.state.selection;
      const insert = () => view.state.tr.insertText(letter, from, to);
      if (!view.someProp("handleTextInput", (handle) => handle(view, from, to, letter, insert))) view.dispatch(insert());
    }
  });

export const press = (key: string, more: KeyboardEventInit = {}) =>
  act(async () => void fireEvent.keyDown(page(), { key, ...more }));

/** Selects the first place with these words. */
export const choose = (words: string) =>
  act(async () => {
    page().focus();
    editor().state.doc.descendants((node, pos) => {
      const at = node.isText ? (node.text ?? "").indexOf(words) : -1;
      if (at >= 0) editor().commands.setTextSelection({ from: pos + at, to: pos + at + words.length });
      return true;
    });
  });

export const paste = (data: Record<string, string>, files: File[] = []) =>
  act(async () => {
    fireEvent.paste(page(), {
      clipboardData: { files, types: Object.keys(data), items: [], getData: (type: string) => data[type] ?? "" },
    });
  });

export async function openNotes(scenario?: Scenario, prepare?: () => void) {
  const user = await renderApp(scenario, prepare);
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  await screen.findByRole("textbox", { name: "My thoughts" });
  return user;
}

export { button };
