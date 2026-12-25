import { screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { backend } from "./mock/backend";
import { button, chooseMore, openTranscript, renderApp } from "./render-app";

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

it("saves a correction when a shortcut leaves the meeting", async () => {
  const user = await openTranscript();
  await user.click(within(row(0)).getByRole("button", { name: "Edit text" }));
  await user.type(await screen.findByRole("textbox", { name: "Edit text" }), " Welcome back.");
  // The field goes with the page, without losing the keyboard first.
  await user.keyboard("{Meta>}[[{/Meta}");
  await waitFor(() => expect(screen.queryByRole("textbox", { name: "Edit text" })).toBeNull());
  await waitFor(() => expect(backend.called("edit_segment")).toHaveLength(1));
  expect(String(backend.called("edit_segment")[0]?.text)).toMatch(/^Good morning, everyone\..* Welcome back\.$/);
});

it("keeps a passage marked as playing when an earlier one could not be played", async () => {
  const user = await openTranscript();
  let fail = () => {};
  const failed = new Promise<never>((_, reject) => {
    fail = () => reject({ code: "io", message: "The audio could not be read.", action: null });
  });
  const invoke = backend.invoke.bind(backend);
  let first = true;
  const slow = vi.spyOn(backend, "invoke").mockImplementation((command, args) => {
    if (command !== "play_segment" || !first) return invoke(command, args);
    first = false;
    return failed;
  });
  await user.click(within(row(0)).getByRole("button", { name: "Play" }));
  await user.click(within(row(1)).getByRole("button", { name: "Play" }));
  fail();
  expect(await screen.findByText("The audio could not be read.")).toBeVisible();
  expect(within(row(1)).getByRole("button", { name: "Stop" })).toBeVisible();
  slow.mockRestore();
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
  await chooseMore(user, "Edit speakers");
  const field = await screen.findByRole("textbox", { name: "Name of Speaker 2" });
  await user.clear(field);
  await user.type(field, "Anita{Enter}");
  expect(await screen.findByRole("textbox", { name: "Name of Anita" })).toBeVisible();

  await user.click(button("Merge Anita"));
  await user.click(await screen.findByRole("menuitem", { name: "Priya Raman" }));
  expect(await screen.findByRole("alertdialog")).toHaveTextContent("Merge Anita into Priya Raman?");
  await user.click(button("Merge Speakers"));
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
  expect(await screen.findByRole("tab", { name: /^Speakers/, selected: true })).toBeVisible();
  expect(screen.getByText(/shows a name beside the words/)).toBeVisible();
});

it("says how to see who spoke once the speaker model has been added", async () => {
  const user = await renderApp("speaker-model-added");
  await user.click(await screen.findByRole("button", { name: "Weekly operations sync" }));
  expect(await screen.findByText(/before the model that tells people apart/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Open AI Models" })).toBeNull();
});

it("copies the full transcript with speaker names and timestamps", async () => {
  const user = await openTranscript();
  const spy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  await user.click(button("Copy from this meeting"));
  await user.click(await screen.findByRole("menuitem", { name: "Copy Transcript" }));
  await waitFor(() => expect(spy).toHaveBeenCalledTimes(1));
  const copied = String(spy.mock.calls[0]?.[0] ?? "");
  expect(copied).toMatch(/\[\d+:\d{2}\] Priya Raman: Good morning, everyone\./);
  expect(await screen.findByText("Copied")).toBeVisible();
  spy.mockRestore();
});

it("assigns and creates folders directly inside a meeting", async () => {
  const user = await openTranscript();
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: /folder/i }));
  const picker = await screen.findByRole("dialog", { name: /Folders for/i });
  await user.click(within(picker).getByRole("option", { name: "Hiring" }));
  await waitFor(() => expect(backend.called("set_meeting_folder").at(-1)?.folderId).toBe("f-hiring"));
});

it("opens version history, highlights changes, and restores without breaking undo", async () => {
  const user = await openTranscript();
  await user.click(within(row(0)).getByRole("button", { name: "Edit text" }));
  const field = await screen.findByRole("textbox", { name: "Edit text" });
  await user.clear(field);
  await user.type(field, "Good afternoon, everyone.{Enter}");
  expect(await screen.findByText("Good afternoon, everyone.")).toBeVisible();

  await chooseMore(user, "Version history");
  const sheet = await screen.findByRole("dialog", { name: "Version history" });
  const versions = within(sheet).getByRole("complementary", { name: "Versions" });
  expect(await within(versions).findByText("Edited text")).toBeVisible();
  expect(within(versions).getByText("Original transcript")).toBeVisible();

  // Show changes highlights the replacement word.
  const preview = within(sheet).getByRole("region", { name: "Version preview" });
  await waitFor(() => expect(preview.querySelector("ins")).not.toBeNull());
  expect(preview.querySelector("del")).not.toBeNull();

  // Toggling Show changes off hides diff markers.
  await user.click(within(sheet).getByRole("switch", { name: "Show changes" }));
  expect(preview.querySelector("ins")).toBeNull();

  // Select original and restore it.
  await user.click(within(versions).getByRole("button", { name: /Original transcript/ }));
  await user.click(await within(sheet).findByRole("button", { name: "Restore this version" }));
  expect(await screen.findAllByText("Version restored")).not.toHaveLength(0);
  await waitFor(() => expect(row(0)).toHaveTextContent("Good morning, everyone."));

  // Undo still works independently after restoring.
  await user.click(button("Undo"));
  await waitFor(() => expect(row(0)).toHaveTextContent("Good afternoon, everyone."));
});

it("edits the meeting title inline cleanly", async () => {
  const user = await openTranscript();
  await user.click(screen.getByRole("button", { name: /Rename$/ }));
  const input = await screen.findByRole("textbox", { name: "Meeting title" });
  await user.clear(input);
  await user.type(input, "Quarterly Board Review{Enter}");
  expect(await screen.findByRole("button", { name: "Quarterly Board Review. Rename" })).toBeVisible();
});

it("shows which models made each version and what changed between them", async () => {
  const user = await openTranscript();
  await chooseMore(user, "Version history");
  await user.click(await screen.findByRole("button", { name: "Close" }));
  const [first] = [...backend.state.versions.entries()].filter(([, v]) => v.length > 0);
  if (!first) throw new Error("No version was saved");
  const [meetingId, [original]] = first;
  if (!original) throw new Error("No original");
  const again = structuredClone(original);
  // A new transcription has new passages and speakers.
  again.segments.forEach((s, i) => (s.id = `again-${i}`));
  const [opening] = again.segments;
  if (opening) opening.text = "Good evening, everyone.";
  Object.assign(again, { id: "v-again", label: "Transcribed again", isOriginal: false });
  again.models = { speech: { id: "sravaani-1.5", name: "SraVaani 1.5" }, speaker: { id: "gone", name: null } };
  backend.state.versions.set(meetingId, [again, original]);

  await chooseMore(user, "Version history");
  const sheet = await screen.findByRole("dialog", { name: "Version history" });
  const versions = within(sheet).getByRole("complementary", { name: "Versions" });
  expect(await within(versions).findByText("SraVaani 1.5")).toBeVisible();
  expect(within(versions).getByText("Whisper Large v3")).toBeVisible();

  const about = within(sheet).getByLabelText("About this version");
  expect(about).toHaveTextContent("Speech modelSraVaani 1.5 (before: Whisper Large v3)");
  expect(about).toHaveTextContent("Speaker modelA model you removed (before:");
  await waitFor(() =>
    expect(about).toHaveTextContent("Changes1 passage changed from the version before"),
  );
});
