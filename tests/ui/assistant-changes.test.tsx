import { act, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import * as notesEdits from "@/stores/notes-edits";
import { useNav } from "@/stores/nav";
import { button, openChange, openEarlier, openPanel, pane } from "./assistant-helpers";
import { backend } from "./mock/backend";

const applied = () => backend.called("apply_assistant_change");
const settled = () => backend.called("settle_assistant_change");
const meeting = (id: string) => backend.state.meetings.find((m) => m.id === id);
/** A page that shows a change itself leaves only a line of it in the Assistant. */
const besideTranscript = (user: UserEvent) => user.click(screen.getByRole("tab", { name: "Transcript" }));
const UNDO = { before: "a", after: "b" };

it("applies only the ticked titles and folders, and undoes them", async () => {
  const user = await openChange("library");
  const card = within(screen.getByRole("region", { name: "Rename and move 4 meetings" }));
  expect(card.getByRole("checkbox", { name: /^Customer interview/ }).closest("li")).toHaveTextContent("New folder");
  // A folder that exists is not new, however it is written.
  expect(card.getByRole("checkbox", { name: /^Vendor onboarding/ }).closest("li")).not.toHaveTextContent("New folder");
  await user.click(card.getByRole("checkbox", { name: /^Customer interview/ }));
  expect(card.getByText("3 of 4")).toBeVisible();
  expect(applied()).toHaveLength(0);
  await user.click(card.getByRole("button", { name: "Apply" }));
  expect(await card.findByText("Applied")).toBeVisible();
  expect(applied()).toEqual([{ messageId: "a-library", changeId: "library", skip: [1] }]);
  expect(meeting("m-ready")?.title).toBe("Branch opening and audit dates");
  await user.click(card.getByRole("button", { name: "Undo" }));
  expect(await card.findByText("Undone")).toBeVisible();
  expect(meeting("m-ready")?.title).toBe("Weekly operations sync");
});

it("shows a long list in part, and cannot apply nothing", async () => {
  const user = await openChange("long");
  expect(pane().getAllByRole("checkbox")).toHaveLength(7);
  await user.click(button("Show all 24"));
  expect(pane().getAllByRole("checkbox")).toHaveLength(25);
  await user.click(pane().getByRole("checkbox", { name: "All" }));
  expect(button("Apply")).toBeDisabled();
});

it("shows only what differs in a summary", async () => {
  const user = await openChange("summary");
  await besideTranscript(user);
  const card = within(screen.getByRole("region", { name: "Change the summary" }));
  expect(card.getByRole("heading", { name: "Overview" })).toBeVisible();
  expect(card.getByRole("heading", { name: "Decisions" })).toBeVisible();
  expect(card.queryByRole("heading", { name: "Key points" })).toBeNull();
  expect(card.getByText("reviewed").tagName).toBe("INS");
  await user.click(card.getByRole("button", { name: "Reject" }));
  expect(await card.findByText("Rejected")).toBeVisible();
  expect(card.queryByRole("heading", { name: "Overview" })).toBeNull();
  await user.click(card.getByRole("button", { name: /Change the summary/ }));
  expect(card.getByRole("heading", { name: "Overview" })).toBeVisible();
  expect(applied()).toHaveLength(0);
});

it("changes the notes through their editor, and undoes it", async () => {
  const apply = vi.spyOn(notesEdits, "applyNotesEdit").mockResolvedValue(UNDO);
  const undo = vi.spyOn(notesEdits, "undoNotesEdit").mockResolvedValue(undefined);
  const user = await openChange("notes");
  await user.click(button("Apply"));
  expect(await pane().findByText("Applied")).toBeVisible();
  expect(button(/^Add to my notes/)).toHaveFocus();
  expect(apply).toHaveBeenCalledWith("m-review", { spot: { kind: "end" }, markdown: expect.stringContaining("## Follow-up") });
  expect(settled()[0]).toMatchObject({ state: "applied", notes: UNDO });
  await user.click(button("Undo"));
  expect(await pane().findByText("Undone")).toBeVisible();
  expect(undo).toHaveBeenCalledWith("m-review", UNDO);
  vi.restoreAllMocks();
});

it("takes notes back when the change could not be recorded", async () => {
  vi.spyOn(notesEdits, "applyNotesEdit").mockResolvedValue(UNDO);
  const undo = vi.spyOn(notesEdits, "undoNotesEdit").mockResolvedValue(undefined);
  const user = await openChange("notes");
  backend.failNext("settle_assistant_change", { code: "disk_full", message: "The disk is full.", action: null });
  await user.click(button("Apply"));
  expect(await pane().findByRole("alert")).toHaveTextContent("The disk is full.");
  expect(undo).toHaveBeenCalledOnce();
  expect(button("Apply")).toBeEnabled();
  vi.restoreAllMocks();
});

it("puts an answer in the notes", async () => {
  const apply = vi.spyOn(notesEdits, "applyNotesEdit").mockResolvedValue(UNDO);
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.click(button("Insert into my notes"));
  expect((await screen.findAllByText("Added to my notes"))[0]).toBeVisible();
  expect(apply).toHaveBeenCalledWith("m-review", { spot: { kind: "end" }, markdown: expect.not.stringContaining("[1]") });
  vi.restoreAllMocks();
});

it("applies several changes together, and says which one failed", async () => {
  vi.spyOn(notesEdits, "applyNotesEdit").mockResolvedValue(UNDO);
  const user = await openChange("all");
  await besideTranscript(user);
  backend.failNext("apply_assistant_change", { code: "invalid_state", message: "The summary has changed since.", action: null });
  await user.click(button("Apply all 3"));
  await waitFor(() => expect(pane().getAllByText("Applied")).toHaveLength(2));
  const card = within(screen.getByRole("region", { name: "Change the summary" }));
  expect(card.getByRole("alert")).toHaveTextContent("The summary has changed since.");
  expect(card.getByRole("button", { name: "Apply" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: /Apply all/ })).toBeNull();
  vi.restoreAllMocks();
});

it("applies a change once when it is clicked while all are being applied", async () => {
  const apply = vi.spyOn(notesEdits, "applyNotesEdit").mockResolvedValue(UNDO);
  const user = await openChange("all");
  await besideTranscript(user);
  // The first of the three takes a while.
  let release = () => {};
  const invoke = backend.invoke.bind(backend);
  const waited = new Promise<void>((resolve) => (release = resolve));
  let first = true;
  vi.spyOn(backend, "invoke").mockImplementation(async (command, args) => {
    if (command === "apply_assistant_change" && first) {
      first = false;
      await waited;
    }
    return invoke(command, args);
  });
  await user.click(button("Apply all 3"));
  const notes = within(screen.getByRole("region", { name: /^Add to my notes/ }));
  await user.click(notes.getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(settled()).toHaveLength(1));
  release();
  await waitFor(() => expect(pane().getAllByText("Applied")).toHaveLength(3));
  expect(apply).toHaveBeenCalledOnce();
  expect(pane().queryByRole("alert")).toBeNull();
  vi.restoreAllMocks();
});

it("asks before a meeting is deleted", async () => {
  const user = await openChange("deleteMeeting");
  await user.click(button("Delete…"));
  const question = within(await screen.findByRole("alertdialog"));
  await user.click(question.getByRole("button", { name: "Cancel" }));
  expect(meeting("m-silent")).toBeDefined();
  await user.click(button("Delete…"));
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete Meeting" }));
  await waitFor(() => expect(settled()[0]).toMatchObject({ changeId: "deleteMeeting", state: "applied" }));
  expect(meeting("m-silent")).toBeUndefined();
  expect(pane().queryByRole("button", { name: "Undo" })).toBeNull();
});

it("goes somewhere only on a click", async () => {
  const user = await openChange("open");
  expect(useNav.getState().route).toMatchObject({ id: "m-review" });
  await user.click(button("Open Weekly operations sync, Transcript"));
  expect(useNav.getState().route).toEqual({ name: "transcript", id: "m-ready", part: "transcript" });
});

it("starts a recording only on a click", async () => {
  const user = await openChange("record");
  expect(backend.called("start_recording")).toHaveLength(0);
  await user.click(pane().getByRole("button", { name: "Start Recording" }));
  await waitFor(() => expect(backend.called("start_recording")).toHaveLength(1));
});

it.each([
  ["createFolder", "New folder", "Client calls"],
  ["renameFolder", "Rename folder", "Hiring becomes People"],
  ["deleteFolder", "Remove folder", "The meetings in it are kept."],
  ["speaker", "Rename speaker", "Speaker 2 becomes Anitha"],
  ["mergeSpeakers", "Same person", "Speaker 4 becomes Karthik S"],
  ["passage", "Correct the transcript at 0:49", "sent"],
  ["summarise", "Summarise 2 meetings", "Incident review"],
  ["transcribeAgain", "Transcribe again", "Weekly operations sync"],
])("explains and applies: %s", async (kind, name, says) => {
  const user = await openChange(kind);
  const card = screen.getByRole("region", { name });
  expect(card.textContent?.replace(/\s+/g, " ")).toContain(says);
  await user.click(within(card).getByRole("button", { name: "Apply" }));
  expect(await within(card).findByText("Applied")).toBeVisible();
  await act(async () => undefined);
});
