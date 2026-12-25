import "@/features/notes/editor/notes-editor";
import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { go, useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import { setSummary } from "./mock/commands-summary";
import type { Scenario } from "./mock/state";
import { makeSummary } from "./mock/summaries";
import { button, openTranscript, renderApp } from "./render-app";

const TITLE = "Vendor onboarding review";
const tab = (name: string) => screen.getByRole("tab", { name });
const text = () => screen.findByRole("textbox", { name: "Summary" });
const note = () => within(screen.getByRole("article", { name: "Summary" }));
const change = (next: Parameters<typeof setSummary>[2]) =>
  act(async () => setSummary(backend.state, "m-review", next));

/** Opens the meeting, on the summary if there is one. */
async function open(scenario: Scenario, prepare?: () => void) {
  const user = await renderApp(scenario, prepare);
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await screen.findByRole("tab", { name: "Summary" });
  return user;
}
async function openSummary(scenario: Scenario) {
  const user = await open(scenario);
  await user.click(tab("Summary"));
  return user;
}
/** Opens it where it is written already, and waits for its text. */
async function openWritten(scenario: Scenario) {
  const user = await open(scenario);
  await text();
  return user;
}

it("opens on the summary when there is one, and shows all of it", async () => {
  const user = await openWritten("summary");
  expect(tab("Summary")).toHaveAttribute("aria-selected", "true");
  expect(note().getByText(/^The team went through the vendor list/)).toBeVisible();
  expect(note().getAllByRole("heading").map((h) => h.textContent)).toEqual(["Key points", "Decisions", "To-dos"]);
  const mark = note().getByText(/^Mark the retention clause/).closest("li");
  expect(mark).toHaveTextContent("Karthik S");
  expect(note().getByText(/Written by Gemma 4 12B on .* It can contain mistakes/)).toBeVisible();
  expect(screen.queryByRole("list", { name: "Transcript" })).toBeNull();
  // These change the transcript, which is not showing.
  expect(screen.queryByRole("button", { name: "Copy transcript" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "More actions" }));
  expect(await screen.findByRole("menuitem", { name: "Rename" })).toBeVisible();
  for (const name of ["Edit speakers", "Version history"]) {
    expect(screen.queryByRole("menuitem", { name })).toBeNull();
  }
});

it("leaves out sections with nothing in them", async () => {
  await openWritten("summary-short");
  expect(note().queryAllByRole("heading")).toHaveLength(0);
});

it("shows text from a meeting as plain text", async () => {
  const markup = '<img src="x" onerror="alert(1)"> **bold**';
  await openWritten("summary");
  await change({ summary: makeSummary({ overview: markup }) });
  expect(await note().findByText(markup)).toBeVisible();
  expect(document.querySelector("article img")).toBeNull();
});

it("opens on the transcript without a summary, and asks for one with one button", async () => {
  const user = await openTranscript();
  expect(tab("Transcript")).toHaveAttribute("aria-selected", "true");
  await user.click(tab("Summary"));
  expect(screen.getByText("No summary yet")).toBeVisible();
  await user.click(button("Summarise"));
  expect(backend.called("summarize_meeting")).toEqual([{ meetingId: "m-review" }]);
  expect(await screen.findByText("Waiting to summarise")).toBeVisible();

  await change({ state: { kind: "writing", progress: 0.5 } });
  expect(await screen.findByRole("progressbar", { name: "Writing the summary" })).toHaveAttribute("aria-valuenow", "50");
  await change({ state: { kind: "idle" }, summary: makeSummary() });
  expect(await screen.findByRole("article", { name: "Summary" })).toBeVisible();
});

it("does not leave the transcript by itself when a summary is ready", async () => {
  await openTranscript();
  await change({ summary: makeSummary() });
  expect(tab("Transcript")).toHaveAttribute("aria-selected", "true");
});

it("cancels a summary that is waiting or being written", async () => {
  const user = await openSummary("summary-writing");
  expect(screen.getByText("62%")).toBeVisible();
  await user.click(button("Cancel"));
  expect(backend.called("cancel_summary")).toEqual([{ meetingId: "m-review" }]);
  expect(await screen.findByText("No summary yet")).toBeVisible();
});

it("says why a summary failed and tries again", async () => {
  const user = await openSummary("summary-failed");
  expect(screen.getByRole("alert")).toHaveTextContent("There wasn't enough free memory to write the summary.");
  await user.click(button("Try again"));
  expect(await screen.findByText("Waiting to summarise")).toBeVisible();
});

it("reports it when a summary cannot be started", async () => {
  const user = await openTranscript();
  await user.click(tab("Summary"));
  backend.failNext("summarize_meeting", { code: "invalid_state", message: "The transcript isn't ready.", action: null });
  await user.click(button("Summarise"));
  expect((await screen.findAllByText("The transcript isn't ready."))[0]).toBeVisible();
  expect(button("Summarise")).toBeEnabled();
});

it("offers to update an outdated summary, which stays readable meanwhile", async () => {
  const user = await openWritten("summary-outdated");
  expect(screen.getByText(/The transcript has changed since/)).toBeVisible();
  await user.click(button("Update"));
  expect(await screen.findByText("Waiting to start")).toBeVisible();
  expect(note().getByText(/^The team went through/)).toBeVisible();
  await change({
    state: { kind: "failed", error: { code: "worker_crashed", message: "Summarising stopped.", action: null } },
  });
  expect(await screen.findByRole("alert")).toHaveTextContent("Summarising stopped.");
  expect(note().getByText(/^The team went through/)).toBeVisible();
});

it("writes it again with another model", async () => {
  const user = await open("summary");
  await user.click(button("Summarise again"));
  expect(backend.called("summarize_meeting")).toHaveLength(1);
});

it("leads to the models when none can write summaries", async () => {
  const user = await openSummary("no-summary-model");
  expect(screen.getByText("Choose a model for summaries")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Summarise" })).toBeNull();
  await user.click(button("Open AI Models"));
  expect(useNav.getState().route).toEqual({ name: "models", show: "summaries" });
  expect(await screen.findByRole("region", { name: "Summaries and Assistant" })).toBeVisible();
});

it("still opens the transcript when the summary cannot be read", async () => {
  const user = await open("summary", () =>
    backend.failNext("get_summary", { code: "internal", message: "The summary can't be read.", action: null }),
  );
  expect(await screen.findByRole("list", { name: "Transcript" })).toBeVisible();
  await user.click(tab("Summary"));
  expect(screen.getByRole("alert")).toHaveTextContent("The summary can't be read.");
  await user.click(button("Try again"));
  expect(await screen.findByRole("article", { name: "Summary" })).toBeVisible();
});

it("leads from a search to the summary when only that has the words", async () => {
  await renderApp("summary");
  await change({ summary: makeSummary({ overview: "A new addendum is needed." }) });
  act(() => go({ name: "transcript", id: "m-review", find: "Addendum" }));
  expect(await screen.findByRole("tab", { name: "Summary" })).toHaveAttribute("aria-selected", "true");
  act(() => go({ name: "meetings" }));
  act(() => go({ name: "transcript", id: "m-review", find: "vendor list and close" }));
  expect(await screen.findByRole("tab", { name: "Transcript" })).toHaveAttribute("aria-selected", "true");
});

it("copies the summary as plain text", async () => {
  const user = await open("summary");
  const spy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  await user.click(await screen.findByRole("button", { name: "Copy" }));
  await waitFor(() => expect(spy).toHaveBeenCalledTimes(1));
  const copied = String(spy.mock.calls[0]?.[0]);
  expect(copied).toMatch(/^The team went through/);
  expect(copied).toContain("To-dos\n\n[ ] Send the draft to the legal team this afternoon. (Speaker 4)");
  expect(copied).toContain("[ ] Check the numbers for March again.");
  expect(await screen.findByText("Copied")).toBeVisible();
  spy.mockRestore();
});

it.each(["the keyboard", "the button"])("searches the transcript from the summary, with %s", async (way) => {
  const user = await open("summary");
  if (way === "the button") await user.click(button("Find in transcript"));
  else await user.keyboard("{Meta>}f{/Meta}");
  const field = await screen.findByRole("searchbox", { name: "Search transcript" });
  expect(tab("Transcript")).toHaveAttribute("aria-selected", "true");
  await waitFor(() => expect(field).toHaveFocus());
  await user.type(field, "vendor");
  expect(await screen.findByText("1 of 15")).toBeVisible();
  await user.click(tab("Summary"));
  expect(screen.queryByRole("searchbox", { name: "Search transcript" })).toBeNull();
});

it("does not undo a transcript edit that is out of sight", async () => {
  const user = await openTranscript();
  await user.click(screen.getAllByRole("button", { name: "Flag for review" })[0] as HTMLElement);
  await screen.findByRole("button", { name: "Undo" });
  await user.click(tab("Summary"));
  await user.keyboard("{Meta>}z{/Meta}");
  expect(backend.called("undo_edit")).toHaveLength(0);
});

it("switches with the arrow keys", async () => {
  const user = await open("summary");
  act(() => tab("Summary").focus());
  await user.keyboard("{ArrowRight}");
  expect(tab("My notes")).toHaveAttribute("aria-selected", "true");
});

it("keeps the summary out of the console and out of storage", async () => {
  const log = vi.spyOn(console, "log");
  await open("summary");
  expect(log).not.toHaveBeenCalled();
  expect(JSON.stringify({ ...localStorage, ...sessionStorage })).not.toContain("vendor");
  log.mockRestore();
});
