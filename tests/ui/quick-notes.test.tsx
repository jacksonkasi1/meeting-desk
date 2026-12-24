import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import "@/features/notes/editor/notes-editor";
import { QuickNotes } from "@/features/quick-notes/quick-notes";
import { useQuickNotes } from "@/stores/quick-notes";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const tabs = () => within(screen.getByRole("navigation", { name: "Open notes" }));
const open = () => useQuickNotes.getState().desk?.open;
const current = () => useQuickNotes.getState().desk?.current;
const note = () => screen.findByRole("textbox", { name: "Note" });
const key = (letter: string) => `{Meta>}${letter}{/Meta}`;

async function show(scenario: Scenario = "quick-notes") {
  history.replaceState(null, "", "/quick-notes.html");
  backend.reset(scenario);
  const user = userEvent.setup();
  render(<QuickNotes />);
  await note();
  return user;
}

it("opens as it was left", async () => {
  await show();
  expect(await note()).toHaveTextContent("Ask who keeps the audit logs");
  expect(tabs().getByRole("button", { name: "Vendor call" })).toHaveAttribute("aria-current", "page");
  expect(tabs().getByRole("button", { name: "Train at 18:40 from platform 6" })).not.toHaveAttribute("aria-current");
});

it("begins with an empty note, once", async () => {
  await show("empty");
  await act(async () => bus.emit("window-opened"));
  await waitFor(() => expect(backend.called("wanted_quick_note").length).toBeGreaterThan(1));
  expect(backend.called("new_quick_note")).toHaveLength(1);
  expect(tabs().getByRole("button", { name: "Untitled" })).toBeVisible();
});

it("opens the note another window asked for", async () => {
  await show();
  backend.state.quick.wanted = "q-books";
  await act(async () => bus.emit("window-opened"));
  await waitFor(() => expect(current()).toBe("q-books"));
  expect(open()).toEqual(["q-vendor", "q-train", "q-books"]);
  await waitFor(async () => expect(await note()).toHaveTextContent("Books to read"));
});

it("finds words in all notes and opens one", async () => {
  const user = await show();
  await user.keyboard(key("f"));
  const field = await screen.findByRole("searchbox", { name: "Search notes" });
  await waitFor(() => expect(field).toHaveFocus());
  await user.keyboard("short");
  const list = screen.getByRole("list", { name: "Notes" });
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  await user.click(within(list).getByRole("button", { name: "Books to read" }));
  expect(current()).toBe("q-books");
  await user.clear(field);
  await user.type(field, "zebra");
  expect(await screen.findByText("No match")).toBeVisible();
  await user.click(button("Hide notes"));
  await waitFor(() => expect(backend.state.quick.desk.listOpen).toBe(false));
});

it("closes tabs, and the window with the last one", async () => {
  const user = await show();
  await user.keyboard(key("w"));
  await waitFor(() => expect(open()).toEqual(["q-train"]));
  expect(current()).toBe("q-train");
  expect(backend.called("close_window")).toHaveLength(0);
  await user.keyboard(key("w"));
  await waitFor(() => expect(backend.called("close_window")).toHaveLength(1));
  await waitFor(() => expect(backend.state.quick.desk.open).toEqual([]));
});

it("deletes a note at once and brings it back in its place", async () => {
  const user = await show();
  await user.click(button("Delete note"));
  await waitFor(() => expect(open()).toEqual(["q-train"]));
  await user.click(await screen.findByRole("button", { name: "Undo" }));
  await waitFor(() => expect(open()).toEqual(["q-vendor", "q-train"]));
  expect(current()).toBe("q-vendor");
});

it("belongs to a meeting, and to none again", async () => {
  const user = await show();
  await user.pointer({ keys: "[MouseRight]", target: tabs().getByRole("button", { name: /^Train/ }) });
  await user.click(await screen.findByRole("menuitem", { name: "Add to a meeting…" }));
  await user.type(await screen.findByRole("searchbox", { name: "Find a meeting" }), "hiring");
  const meetings = screen.getByRole("list", { name: "Meetings" });
  await user.click(within(meetings).getByRole("button", { name: "Hiring panel, platform engineer" }));
  await waitFor(() => expect(backend.called("attach_quick_note")).toHaveLength(1));
  await user.click(tabs().getByRole("button", { name: /^Train/ }));
  await user.click(await screen.findByRole("button", { name: "Hiring panel, platform engineer" }));
  await waitFor(() => expect(backend.called("open_main")[0]?.route).toMatch(/^transcript\//));
  await user.pointer({ keys: "[MouseRight]", target: tabs().getByRole("button", { name: /^Train/ }) });
  await user.click(await screen.findByRole("menuitem", { name: "Remove from the meeting" }));
  await waitFor(() => expect(backend.called("attach_quick_note").at(-1)).toEqual({ id: "q-train", meetingId: null }));
});

it("brings an earlier version back", async () => {
  const user = await show();
  await user.click(button("Earlier versions"));
  const [first] = await screen.findAllByRole("button", { name: "Bring back" });
  if (first) await user.click(first);
  await waitFor(async () => expect(await note()).toHaveTextContent("Ask who keeps the logs."));
  expect(await note()).not.toHaveTextContent("audit");
});

it("saves and becomes read-only when another window writes, until it is clicked", async () => {
  const user = await show();
  await act(async () => bus.emit("notes-claimed", { key: "quick:q-vendor", window: "main" }));
  await user.click(await screen.findByRole("button", { name: /Open in another window/ }));
  await waitFor(() => expect(backend.called("claim_notes").filter(({ key: k }) => k === "quick:q-vendor")).toHaveLength(2));
  expect(backend.called("release_notes")).toContainEqual({ key: "quick:q-vendor" });
  await waitFor(() => expect(screen.queryByText(/Open in another window/)).toBeNull());
});

it("changes the size of the window and of the words", async () => {
  const user = await show();
  await user.click(button("Make larger"));
  await waitFor(() => expect(button("Make smaller")).toBeVisible());
  expect(backend.called("resize_quick_notes")).toEqual([{ large: true }]);
  await user.click(button("Text size"));
  await user.click(await screen.findByRole("menuitemradio", { name: "Large" }));
  await waitFor(() => expect(backend.state.quick.desk.textSize).toBe(2));
});
