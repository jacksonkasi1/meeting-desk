import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { notesText, toBlocks } from "@/lib/note-blocks";
import { backend } from "./mock/backend";
import { doc, button, editor, openNotes, page, paste, press, write } from "./notes-editor";
import { line, PICTURE, nodeOf, FILE } from "./mock/notes";

const png = (size = 8, type = "image/png", name = "image.png") => new File([new Uint8Array(size)], name, { type });
const saved = () => backend.state.notes.get("m-review");
const kinds = () => toBlocks(saved()).map(({ type }) => type);

const realInvoke = backend.invoke;
afterEach(() => {
  backend.invoke = realInvoke;
});

it("puts a pasted picture where the cursor is, goes on below it, and removes it again", async () => {
  const user = await openNotes();
  await write("BeforeAfter");
  await act(async () => void editor().commands.setTextSelection(7));
  await paste({}, [png()]);
  expect(await screen.findByRole("group", { name: "Picture" })).toBeVisible();
  await write("Then ");
  await waitFor(() => expect(kinds()).toEqual(["paragraph", "picture", "paragraph"]));
  await waitFor(() => expect(notesText(toBlocks(saved()))).toBe("Before\n\nThen After"));
  // Without the "data:" in front.
  expect(backend.called("add_note_picture")[0]?.data).toBe("AAAAAAAAAAA=");

  await user.click(button("Show larger"));
  expect(await screen.findByRole("dialog", { name: "Picture" })).toBeVisible();
  await user.keyboard("{Escape}");
  await user.click(button("Remove picture"));
  expect(screen.queryByRole("group", { name: "Picture" })).toBeNull();
  await press("z", { metaKey: true });
  expect(await screen.findByRole("group", { name: "Picture" })).toBeVisible();
});

it("goes on while a picture is being added, on another screen too", async () => {
  const user = await openNotes();
  let release = () => {};
  const invoke = backend.invoke.bind(backend);
  backend.invoke = async (command, args) => {
    if (command === "add_note_picture") await new Promise<void>((resolve) => (release = resolve));
    return invoke(command, args);
  };
  await paste({}, [png()]);
  expect(await screen.findByText("Adding picture…")).toBeVisible();
  await write("Meanwhile");
  await user.click(button("Settings"));
  await act(async () => release());
  await waitFor(() => expect(kinds()).toEqual(["picture", "paragraph"]));
  expect(notesText(toBlocks(saved()))).toBe("Meanwhile");
});

it("saves what is written while a picture is still being added", async () => {
  await openNotes();
  let release = () => {};
  const invoke = backend.invoke.bind(backend);
  backend.invoke = async (command, args) => {
    if (command === "add_note_picture") await new Promise<void>((resolve) => (release = resolve));
    return invoke(command, args);
  };
  await paste({}, [png()]);
  expect(await screen.findByText("Adding picture…")).toBeVisible();
  await write("Meanwhile");
  await waitFor(() => expect(notesText(toBlocks(saved()))).toBe("Meanwhile"));
  await act(async () => release());
  await waitFor(() => expect(kinds()).toEqual(["picture", "paragraph"]));
});

it.each<[string, File, string]>([
  ["too large", png(10 * 1024 * 1024 + 1), "This picture is too large."],
  ["of another kind", png(8, "image/heic"), "This kind of picture can't be added."],
])("explains a picture that is %s, and leaves the text as it was", async (_, file, message) => {
  await openNotes();
  await write("Words");
  await paste({}, [file]);
  expect((await screen.findAllByText(message))[0]).toBeVisible();
  expect(page()).toHaveTextContent(/^Words$/);
  expect(backend.called("add_note_picture")).toHaveLength(0);
});

it("gives the place up when a picture could not be added", async () => {
  await openNotes();
  backend.failNext("add_note_picture", { code: "invalid_input", message: "A meeting can have up to 50 pictures.", action: null });
  await paste({}, [png()]);
  expect((await screen.findAllByText("A meeting can have up to 50 pictures."))[0]).toBeVisible();
  expect(screen.queryByText("Adding picture…")).toBeNull();
});

it("takes the text when an app copied it as a picture too", async () => {
  await openNotes();
  await paste({ "text/plain": "A1 B1" }, [png()]);
  expect(backend.called("add_note_picture")).toHaveLength(0);
  await paste({ "text/plain": "shot.png" }, [png(8, "image/png", "shot.png")]);
  await waitFor(() => expect(backend.called("add_note_picture")).toHaveLength(1));
});

it("shows in place that a picture is damaged", async () => {
  await openNotes("notes");
  const picture = await screen.findByRole("group", { name: "Picture" });
  await waitFor(() => expect(picture.querySelector("img")).not.toBeNull());
  fireEvent.error(picture.querySelector("img") as HTMLElement);
  expect(await screen.findByText("This picture can't be shown.")).toBeVisible();
});

it("selects a picture with the keyboard, shows it larger and deletes it", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", doc(nodeOf(PICTURE), line("Below"))));
  await screen.findByRole("group", { name: "Picture" });
  await act(async () => {
    page().focus();
    editor().commands.setNodeSelection(0);
  });
  await press("Enter");
  expect(await screen.findByRole("dialog", { name: "Picture" })).toBeVisible();
  await act(async () => void fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" }));
  await press("Backspace");
  await waitFor(() => expect(kinds()).toEqual(["paragraph"]));
});

it("gives an attached file back, and removes it", async () => {
  const user = await openNotes("default", () => backend.state.notes.set("m-review", doc(nodeOf(FILE), line("Below"))));
  expect(await screen.findByRole("group", { name: FILE.name })).toHaveTextContent("2 MB");
  await user.click(button("Save a Copy"));
  expect(backend.called("save_note_file")).toEqual([{ meetingId: "m-review", id: FILE.id }]);
  await user.click(button(`Remove ${FILE.name}`));
  await waitFor(() => expect(kinds()).toEqual(["paragraph"]));
});

it("attaches a file chosen from the menu", async () => {
  await openNotes();
  await write("/file");
  await press("Enter");
  expect(await screen.findByRole("group", { name: "Budget.xlsx" })).toBeVisible();
  expect(backend.called("add_note_file")).toEqual([{ meetingId: "m-review", path: "/Users/me/Budget.xlsx" }]);
});
