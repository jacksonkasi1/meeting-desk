import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { openNotes } from "./notes-editor";
import { button, renderApp } from "./render-app";

it("opens Quick Notes from the sidebar", async () => {
  const user = await renderApp();
  await user.click(button("Quick Notes"));
  await waitFor(() => expect(backend.called("open_quick_notes")).toEqual([{ id: null }]));
});

it("shows the quick notes of a meeting and opens them where they are written", async () => {
  const user = await openNotes("quick-notes");
  const notes = await screen.findByRole("region", { name: "Quick notes" });
  await user.click(within(notes).getByRole("button", { name: "Vendor call" }));
  await waitFor(() => expect(backend.called("open_quick_notes")).toEqual([{ id: "q-vendor" }]));
  await act(async () => {
    backend.state.quick.notes.forEach((note) => (note.meetingId = null));
    bus.emit("quick-notes-changed");
  });
  await waitFor(() => expect(screen.queryByRole("region", { name: "Quick notes" })).toBeNull());
});

it("says that a quick note stays when its meeting is deleted", async () => {
  const user = await renderApp("quick-notes");
  await user.click(await screen.findByRole("checkbox", { name: "Select Vendor onboarding review" }));
  await user.click(button(/^Delete/));
  const question = await screen.findByRole("alertdialog");
  expect(await within(question).findByText(/The quick note added to it is kept in Quick Notes/)).toBeVisible();
});

it("hands My thoughts to another window and takes them back with a click", async () => {
  const user = await openNotes("notes");
  await act(async () => bus.emit("notes-claimed", { key: "m-review", window: "notetaker" }));
  const back = await screen.findByRole("button", { name: /Open in another window/ });
  expect(screen.getByRole("textbox", { name: "My thoughts" })).toHaveAttribute("contenteditable", "false");
  expect(backend.called("release_notes")).toEqual([{ key: "m-review" }]);
  await user.click(back);
  await waitFor(() => expect(screen.getByRole("textbox", { name: "My thoughts" })).toHaveAttribute("contenteditable", "true"));
  expect(backend.called("claim_notes")).toHaveLength(2);
});
