import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, openTranscript, renderApp } from "./render-app";

const rows = () => within(screen.getByRole("list", { name: "Transcript" })).getAllByRole("listitem");
const row = (index: number) => {
  const found = rows()[index];
  if (!found) throw new Error(`No row ${index}`);
  return found;
};

it("renders only the rows in view of a long transcript", async () => {
  await openTranscript(
    "All-day strategy workshop with the regional leadership team and external advisers",
  );
  expect(row(0)).toHaveAttribute("aria-setsize", "5000");
  expect(rows().length).toBeLessThan(60);
});

it("edits a passage with Enter and cancels with Escape", async () => {
  const user = await openTranscript();
  await user.click(within(row(0)).getByRole("button", { name: "Edit text" }));
  const field = await screen.findByRole("textbox", { name: "Edit text" });
  await user.clear(field);
  await user.type(field, "Hello again.{Enter}");
  expect(await screen.findByText("Hello again.")).toBeVisible();

  await user.click(within(row(1)).getByRole("button", { name: "Edit text" }));
  await user.type(await screen.findByRole("textbox", { name: "Edit text" }), " never saved{Escape}");
  expect(screen.queryByText(/never saved/)).toBeNull();
  expect(backend.called("edit_segment")).toHaveLength(1);
});

it("keeps the text when an edit cannot be saved", async () => {
  const user = await openTranscript();
  backend.failNext("edit_segment", { code: "storage_unavailable", message: "The change was not saved.", action: "Reconnect the disk." });
  await user.click(within(row(0)).getByRole("button", { name: "Edit text" }));
  await user.type(await screen.findByRole("textbox", { name: "Edit text" }), " more{Enter}");
  expect(await screen.findAllByText("The change was not saved.")).not.toHaveLength(0);
  expect(row(0)).toHaveTextContent("Good morning, everyone.");
});

it("undoes an edit with Cmd+Z", async () => {
  const user = await openTranscript();
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  await user.click(within(row(0)).getByRole("button", { name: "Flag for review" }));
  await waitFor(() => expect(row(0)).toHaveTextContent("Flagged by you"));
  expect(button("Undo")).toBeEnabled();
  await user.keyboard("{Meta>}z{/Meta}");
  await waitFor(() => expect(row(0)).not.toHaveTextContent("Flagged by you"));
});

it("assigns an existing, unknown and new speaker", async () => {
  const user = await openTranscript();
  const choose = async (name: string) => {
    await user.click(within(row(0)).getByRole("button", { name: "Change speaker" }));
    await user.click(await screen.findByRole("menuitem", { name }));
  };
  await choose("Karthik S");
  await waitFor(() => expect(row(0)).toHaveTextContent("Karthik S"));
  await choose("Unknown speaker");
  await waitFor(() => expect(row(0)).toHaveTextContent("Unknown speaker"));
  await choose("New speaker…");
  await user.type(await screen.findByLabelText("Name"), "Dev{Enter}");
  await waitFor(() => expect(row(0)).toHaveTextContent("Dev"));
});

it("filters by several speakers and resets", async () => {
  const user = await openTranscript();
  const chips = within(screen.getByRole("group", { name: "Filter by speaker" }));
  await user.click(chips.getByRole("button", { name: "Karthik S" }));
  await user.click(chips.getByRole("button", { name: "Unknown speaker" }));
  const names = rows().map((r) => /Karthik S|Unknown speaker/.exec(r.textContent ?? "")?.[0]);
  expect(new Set(names)).toEqual(new Set(["Karthik S", "Unknown speaker"]));
  await user.click(chips.getByRole("button", { name: "Show all" }));
  expect(row(0)).toHaveAttribute("aria-setsize", "60");
});

it("shows review reasons and steps through flagged passages", async () => {
  const user = await openTranscript();
  await user.click(button(/12 to check/));
  expect(rows()).toHaveLength(12);
  expect(screen.getAllByText("Speaker is uncertain")).not.toHaveLength(0);
  await user.click(button("Next flagged passage"));
  await waitFor(() => expect(row(0)).toHaveFocus());
  await user.click(button("Previous flagged passage"));
  await waitFor(() => expect(row(11)).toHaveFocus());
});

it("marks a flagged passage as checked", async () => {
  const user = await openTranscript();
  await user.click(within(row(4)).getByRole("button", { name: "Mark as checked" }));
  expect(await screen.findByRole("button", { name: /11 to check/ })).toBeVisible();
  expect(row(4)).not.toHaveTextContent("Speaker is uncertain");
});

it("finds text with Cmd+F and steps through the matches", async () => {
  const user = await openTranscript();
  await user.keyboard("{Meta>}f{/Meta}");
  const field = await screen.findByRole("searchbox", { name: "Search transcript" });
  expect(field).toHaveFocus();
  await user.type(field, "vendor");
  expect(await screen.findByText("1 of 15")).toBeVisible();
  await user.keyboard("{Enter}");
  expect(screen.getByText("2 of 15")).toBeVisible();
  await user.keyboard("{Shift>}{Enter}{Enter}{/Shift}");
  expect(screen.getByText("15 of 15")).toBeVisible();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("searchbox", { name: "Search transcript" })).toBeNull();
});

it("renames a speaker everywhere and merges after confirmation", async () => {
  const user = await openTranscript();
  await user.click(button("Edit Speakers"));
  const field = await screen.findByRole("textbox", { name: "Name of Speaker 2" });
  await user.clear(field);
  await user.type(field, "Anita{Enter}");
  expect(await screen.findByRole("textbox", { name: "Name of Anita" })).toBeVisible();

  await user.click(button("Merge Anita"));
  await user.click(await screen.findByRole("menuitem", { name: "Priya Raman" }));
  expect(await screen.findByRole("alertdialog")).toHaveTextContent("Merge Anita into Priya Raman?");
  await user.click(button("Merge"));
  await waitFor(() => expect(screen.queryByRole("textbox", { name: "Name of Anita" })).toBeNull());
  expect(backend.called("merge_speakers")).toEqual([{ fromId: "m-review-s1", intoId: "m-review-s0" }]);
});

it("removes playback and transcribing again once the audio is gone", async () => {
  const user = await openTranscript("Incident review");
  expect(screen.getByText(/Audio removed/)).toBeVisible();
  expect(within(row(0)).queryByRole("button", { name: "Play" })).toBeNull();
  await user.click(button("More actions"));
  expect(await screen.findByRole("menuitem", { name: /Rename/ })).toBeVisible();
  expect(screen.queryByRole("menuitem", { name: /Transcribe again/ })).toBeNull();
});

it("explains that finishing the review removes the audio", async () => {
  const user = await openTranscript();
  await user.click(button("Finish Review"));
  expect(await screen.findByRole("alertdialog")).toHaveTextContent("The audio is permanently removed, so it can't be played or transcribed again.");
  await user.click(button("Finish and Remove Audio"));
  expect(await screen.findByText(/Audio removed/)).toBeVisible();
  expect(screen.getByText(/Reviewed/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Finish Review" })).toBeNull();
});

it("moves between passages with the keyboard and edits with Enter", async () => {
  const user = await openTranscript();
  row(0).focus();
  await user.keyboard("{ArrowDown}");
  await waitFor(() => expect(row(1)).toHaveFocus());
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("textbox", { name: "Edit text" })).toHaveFocus();
  await user.keyboard("{Escape}");
  await waitFor(() => expect(row(1)).toHaveFocus());
});

it("names a speaker once over consecutive passages, each with its own Play", async () => {
  const user = await openTranscript();
  await user.click(within(row(1)).getByRole("button", { name: "Change speaker" }));
  await user.click(await screen.findByRole("menuitem", { name: "Priya Raman" }));
  // The name stays for screen readers, but is no longer drawn a second time.
  await waitFor(() => expect(within(row(1)).getByText("Priya Raman")).toHaveClass("sr-only"));
  expect(within(row(0)).getByText("Priya Raman")).not.toHaveClass("sr-only");
  expect(within(row(1)).getAllByRole("button", { name: "Play" })).toHaveLength(1);
});

it("reads well without speakers and says how to get them", async () => {
  const user = await renderApp("no-speaker-model");
  await user.click(await screen.findByRole("button", { name: "Weekly operations sync" }));
  expect(await screen.findByRole("list", { name: "Transcript" })).toBeVisible();
  expect(screen.queryByRole("group", { name: "Filter by speaker" })).toBeNull();
  expect(screen.getByText(/doesn't show who spoke/)).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Open AI Models" }));
  expect(await screen.findByText(/Transcripts don't show who spoke yet/)).toBeVisible();
});
