import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { TrashScreen } from "@/features/trash/trash-screen";
import { date } from "@/lib/format";
import { api } from "@/services/api";
import { useToasts } from "@/stores/toasts";
import { moveToTrash } from "@/stores/trash";
import type { Meeting } from "@/types";
import { backend } from "./mock/backend";
import { button, chooseMore, openTranscript } from "./render-app";

const DAY = 86_400_000;
const FAILED = { code: "storage_unavailable" as const, message: "The disk is missing.", action: "Reconnect it." };

beforeEach(() => {
  backend.reset();
  useToasts.setState({ toasts: [] });
});

/** The Trash with these meetings, the last one deleted last. */
async function openTrash(...ids: string[]) {
  for (const id of ids) await api.trashMeeting(id);
  render(<TrashScreen />);
  await rows();
  return userEvent.setup();
}
const rows = () => screen.findAllByRole("listitem");
const toasts = () => useToasts.getState().toasts;
const trashed = (index: number) => {
  const item = backend.state.trash[index];
  if (!item) throw new Error("There are not that many.");
  return item;
};
const meeting = (id: string): Meeting => {
  const found = backend.state.meetings.find((m) => m.id === id);
  if (!found) throw new Error("The mock has changed.");
  return found;
};

it("shows the last deleted first, with its day and the days that are left", async () => {
  for (const id of ["m-ready", "m-review", "m-silent"]) await api.trashMeeting(id);
  Object.assign(trashed(1), { daysLeft: 1, trashedAtMs: Date.now() - 29 * DAY });
  Object.assign(trashed(2), { daysLeft: 0 });
  render(<TrashScreen />);
  const shown = await rows();
  expect(shown.map((row) => row.getAttribute("aria-label"))).toEqual(
    backend.state.trash.map((item) => item.meeting.title),
  );
  expect(shown[0]).toHaveTextContent("30 days left");
  expect(shown[1]).toHaveTextContent(date(trashed(1).trashedAtMs));
  expect(shown[1]).toHaveTextContent("1 day left");
  expect(shown[2]).toHaveTextContent("Will be deleted soon");
});

it("restores a meeting into its folder", async () => {
  meeting("m-ready").folderId = "f-hiring";
  const user = await openTrash("m-ready", "m-silent");
  await user.click(button(`Restore ${trashed(1).meeting.title}`));
  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1));
  expect(meeting("m-ready").folderId).toBe("f-hiring");
});

it("keeps a meeting that could not be restored and says why", async () => {
  const user = await openTrash("m-silent");
  backend.failNext("restore_meeting", FAILED);
  await user.click(button(/^Restore/));
  await waitFor(() => expect(toasts()[0]?.message).toBe("The disk is missing."));
  expect(button(/^Restore/)).toBeEnabled();
});

it("deletes one for good only after a question, which stays open on a failure", async () => {
  const user = await openTrash("m-ready", "m-silent");
  const { title } = trashed(0).meeting;
  const ask = () => user.click(button(`Delete ${title} forever`));
  await ask();
  await user.click(button("Cancel"));
  expect(backend.called("delete_trashed")).toHaveLength(0);
  await ask();
  expect(screen.getByRole("alertdialog")).toHaveTextContent(`Delete “${title}” forever?`);
  backend.failNext("delete_trashed", FAILED);
  await user.click(button("Delete Forever"));
  expect(await screen.findByRole("alert")).toHaveTextContent("The disk is missing.");
  await user.click(button("Delete Forever"));
  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1));
  expect(backend.called("delete_trashed").at(-1)).toEqual({ ids: ["m-silent"] });
});

it("empties the Trash of what was there when it asked", async () => {
  const user = await openTrash("m-ready", "m-silent");
  await user.click(button("Empty Trash…"));
  expect(screen.getByRole("alertdialog")).toHaveTextContent("Delete 2 meetings forever?");
  await api.trashMeeting("m-review");
  await user.click(button("Empty Trash"));
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  expect(backend.called("delete_trashed")).toEqual([{ ids: ["m-silent", "m-ready"] }]);
  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1));
});

it("says so when it is empty, and when it cannot be read", async () => {
  backend.failNext("list_trash", FAILED);
  render(<TrashScreen />);
  expect(await screen.findByRole("alert")).toHaveTextContent("The disk is missing.");
  expect(screen.queryByText("The Trash is empty")).toBeNull();
  await userEvent.setup().click(button("Try again"));
  expect(await screen.findByText("The Trash is empty")).toBeVisible();
  expect(screen.queryByRole("button", { name: /Empty Trash/ })).toBeNull();
});

it("leaves the open meeting when it is deleted, and Undo brings it back", async () => {
  const user = await openTranscript();
  await chooseMore(user, /Delete/);
  const question = within(await screen.findByRole("alertdialog"));
  expect(question.getByText(/goes to the Trash for 30 days/)).toBeVisible();
  await user.click(question.getByRole("button", { name: "Delete Meeting" }));
  expect(await screen.findByText("“Vendor onboarding review” moved to the Trash")).toBeVisible();
  await screen.findByRole("button", { name: "Incident review" });
  expect(screen.queryByRole("button", { name: "Vendor onboarding review" })).toBeNull();
  await user.click(button("Undo"));
  expect(await screen.findByRole("button", { name: "Vendor onboarding review" })).toBeVisible();
});

it("offers Undo for those that were moved when another could not be", async () => {
  const [first, gone] = [meeting("m-ready"), meeting("m-silent")];
  await api.trashMeeting(gone.id);
  await expect(moveToTrash([first, gone])).rejects.toMatchObject({ code: "not_found" });
  expect(toasts()).toHaveLength(1);
  expect(toasts()[0]?.message).toBe(`“${first.title}” moved to the Trash`);
  toasts()[0]?.button?.run();
  await waitFor(() => expect(meeting("m-ready")).toBeDefined());
  expect(trashed(0).meeting.id).toBe("m-silent");
});

it("never moves a meeting that is being recorded", async () => {
  await moveToTrash([{ ...meeting("m-ready"), status: "recording" }]);
  expect(backend.called("trash_meeting")).toHaveLength(0);
  expect(toasts()).toEqual([]);
});
