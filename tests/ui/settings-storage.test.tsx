import { screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

type User = Awaited<ReturnType<typeof renderApp>>;

async function openStorage(scenario?: Scenario, prepare?: () => void) {
  const user = await renderApp(scenario, prepare);
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Storage" }));
  await screen.findByRole("list", { name: "What takes space" });
  return user;
}

const row = (name: string) => {
  const list = screen.getByRole("list", { name: "What takes space" });
  const found = within(list).getAllByRole("listitem").find((item) => within(item).queryByText(name));
  if (!found) throw new Error(`No row ${name}`);
  return found;
};

async function ask(user: User, name: string) {
  await user.click(button(name));
  return within(await screen.findByRole("alertdialog"));
}

const trashOne = () => {
  const meeting = backend.state.meetings.pop();
  if (meeting) backend.state.trash.push({ meeting, trashedAtMs: Date.now(), daysLeft: 30 });
};

it("says how much is used in all, how it is shared and what is free", async () => {
  await openStorage();
  expect(screen.getByText("Used by Meeting Desk").nextSibling).toHaveTextContent("20.0 GB");
  expect(screen.getByText("Free on this Mac").nextSibling).toHaveTextContent("212 GB");
  // The same in words, for those who cannot see the bar.
  expect(screen.getByRole("img", { name: /^Space used/ })).toHaveAccessibleName(
    "Space used: Recordings 1.5 GB, Meetings and notes 18 MB, Search index 11 MB, AI models 18.4 GB",
  );
  expect(row("Recordings")).toHaveTextContent("11 recordings. 7 without a finished transcript are kept.");
  expect(row("Meetings and notes")).toHaveTextContent("12 meetings");
  expect(row("AI models")).toHaveTextContent("7 models");
  expect(row("Trash")).toHaveTextContent("Empty");
  expect(button("Empty Trash…")).toBeDisabled();
});

it("deletes recordings after asking, and keeps those without a transcript", async () => {
  const user = await openStorage();
  const dialog = await ask(user, "Delete recordings…");
  expect(dialog.getByText("Delete 4 recordings?")).toBeVisible();
  expect(dialog.getByText(/can't undo this/)).toBeVisible();
  expect(dialog.getByText(/Transcripts, summaries and notes stay.*7 recordings without a finished transcript are kept/)).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "Delete Recordings" }));
  expect(await screen.findByText("Deleted 4 recordings")).toBeVisible();
  await waitFor(() => expect(row("Recordings")).toHaveTextContent("7 recordings. 7 without"));
  expect(button("Delete recordings…")).toBeDisabled();
  expect(backend.called("clean_storage")).toEqual([{ kind: "audio" }]);
});

it.each([
  ["Delete recordings…"],
  ["Move to Trash: all meetings…"],
  ["Empty Trash…"],
  ["Delete search index…"],
])("%s does nothing when it is cancelled", async (name) => {
  const user = await openStorage("default", trashOne);
  const dialog = await ask(user, name);
  await user.click(dialog.getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  expect(backend.called("clean_storage")).toEqual([]);
  expect(button(name)).toHaveFocus();
});

it("moves all meetings to the Trash, then empties it", async () => {
  const user = await openStorage();
  const dialog = await ask(user, "Move to Trash: all meetings…");
  expect(dialog.getByText("Move 12 meetings to the Trash?")).toBeVisible();
  expect(dialog.getByText(/restore them for 30 days/)).toBeVisible();
  expect(dialog.getByText(/Quick notes stay/)).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "Move to Trash" }));
  expect(await screen.findByText("Moved 12 meetings to the Trash")).toBeVisible();
  await waitFor(() => expect(row("Trash")).toHaveTextContent("12 deleted meetings"));

  const last = await ask(user, "Empty Trash…");
  expect(last.getByText("Delete 12 meetings forever?")).toBeVisible();
  expect(last.getByText(/can't undo this/)).toBeVisible();
  await user.click(last.getByRole("button", { name: "Empty Trash" }));
  expect(await screen.findByText("Deleted 12 meetings for good")).toBeVisible();
  await waitFor(() => expect(row("Trash")).toHaveTextContent("Empty"));
});

it("says how many were left", async () => {
  const user = await openStorage("default", () => {
    const [first] = backend.state.meetings;
    if (first) first.status = "recording";
  });
  const dialog = await ask(user, "Move to Trash: all meetings…");
  expect(dialog.getByText("Move 11 meetings to the Trash?")).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "Move to Trash" }));
  expect(await screen.findByText(/^Moved 11 meetings to the Trash\. 1 was left/)).toBeVisible();
});

it("shows in the question why nothing could be cleaned", async () => {
  const user = await openStorage();
  const dialog = await ask(user, "Delete recordings…");
  backend.failNext("clean_storage", { code: "storage_unavailable", message: "The disk is not connected.", action: null });
  await user.click(dialog.getByRole("button", { name: "Delete Recordings" }));
  expect(await dialog.findByRole("alert")).toHaveTextContent("The disk is not connected.");
});

it("deletes the search index and turns search by meaning off", async () => {
  const user = await openStorage();
  const toggle = screen.getByRole("switch", { name: "Search by meaning" });
  expect(toggle).toBeChecked();
  expect(screen.getByText("Up to date")).toBeVisible();
  const dialog = await ask(user, "Delete search index…");
  expect(dialog.getByText(/still finds the words you type/)).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "Delete Index" }));
  expect(await screen.findByText("Deleted the search index")).toBeVisible();
  await waitFor(() => expect(toggle).not.toBeChecked());
  expect(screen.getByText("Off")).toBeVisible();
  await waitFor(() => expect(button("Delete search index…")).toBeDisabled());
});

it("turns search by meaning off and keeps what is there", async () => {
  const user = await openStorage();
  await user.click(screen.getByRole("switch", { name: "Search by meaning" }));
  await waitFor(() => expect(backend.state.settings.searchByMeaning).toBe(false));
  expect(await screen.findByText(/Not used while search by meaning is off/)).toBeVisible();
  expect(button("Delete search index…")).toBeEnabled();
});

it("says how far the index is", async () => {
  await openStorage("index-building");
  expect(screen.getByText("3 of 12 meetings so far")).toBeVisible();
  backend.state.indexed = 12;
  backend.emit("search-index-changed");
  expect(await screen.findByText("Up to date")).toBeVisible();
});

it("leads to the model that searching by meaning needs", async () => {
  const user = await openStorage("no-search-model");
  expect(screen.getByText("Needs the search model")).toBeVisible();
  await user.click(button("Open AI Models"));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
});

it("removes a model with the same question as AI Models", async () => {
  const user = await openStorage();
  const models = within(screen.getByRole("region", { name: "AI models" }));
  expect(models.getAllByText("In use")).toHaveLength(4);
  let dialog = await ask(user, "Remove Ministral 8B…");
  await user.click(dialog.getByRole("button", { name: "Cancel" }));
  expect(backend.called("remove_model")).toEqual([]);
  dialog = await ask(user, "Remove Ministral 8B…");
  expect(dialog.getByText(/This frees 5.2 GB. You can download it again later./)).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "Remove Model" }));
  await waitFor(() => expect(models.queryByText("Ministral 8B")).toBeNull());
  expect(backend.called("remove_model")).toEqual([{ id: "ministral-8b" }]);
});

it("follows changes made elsewhere", async () => {
  await openStorage();
  trashOne();
  backend.emit("meetings-changed");
  await waitFor(() => expect(row("Trash")).toHaveTextContent("1 deleted meeting"));
});

it("has no accessibility problems", async () => {
  await openStorage();
  const { violations } = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(violations.map((v) => v.id)).toEqual([]);
});
