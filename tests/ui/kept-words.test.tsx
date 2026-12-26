import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import type { LiveLine } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { makeTranscript } from "./mock/transcripts";
import { button, renderApp } from "./render-app";

const WORDS: LiveLine[] = [
  { id: 8, startMs: 1000, text: "We agreed on the budget.", settled: true, speaker: { kind: "you" } },
  { id: 16, startMs: 6000, text: "The audit comes next week.", settled: true, speaker: null },
];

/** From the list of meetings. The same meeting can also be in a list of work. */
async function openMeeting(user: Awaited<ReturnType<typeof renderApp>>, title: RegExp) {
  const [row] = await screen.findAllByRole("button", { name: title });
  if (!row) throw new Error("The meeting is not listed.");
  await user.click(row);
}

/** Opens a meeting whose words were heard live, as after the app was opened again. */
async function open(id: string, title: RegExp, also?: () => void) {
  const user = await renderApp("default", () => {
    backend.state.savedWords.set(id, WORDS);
    also?.();
  });
  await openMeeting(user, title);
  const words = await screen.findByRole("list", { name: "Spoken so far" });
  return { user, words };
}

const meeting = (id: string) => {
  const found = backend.state.meetings.find((m) => m.id === id);
  if (!found) throw new Error("The mock has changed.");
  return found;
};

it("says what a waiting meeting waits for when it is not its turn", async () => {
  await open("m-queued", /Hiring panel/, () => {
    const waiting = backend.state.jobs.find((job) => job.meetingId === "m-queued");
    if (!waiting) throw new Error("The mock has changed.");
    waiting.waitsFor = "dictation";
  });
  expect(screen.getByRole("status").parentElement).toHaveTextContent("Waiting while you dictate");
  expect(screen.queryByText("Waiting to start")).toBeNull();
});

it("shows the words heard live while a meeting waits behind another one", async () => {
  const { words } = await open("m-queued", /Hiring panel/);
  expect(within(words).getByText("We agreed on the budget.")).toBeVisible();
  expect(within(words).getByText("The audit comes next week.")).toBeVisible();
  // One quiet line says what happens, and nothing fills the page instead.
  const status = screen.getByRole("status");
  expect(status).toHaveTextContent(/^Draft\. The final version/);
  expect(status.parentElement).toHaveTextContent("Waiting to start");
  expect(button("Cancel")).toBeEnabled();
  expect(screen.queryByText("Waiting to transcribe")).toBeNull();
  expect(screen.queryByText(/starts when the ones before it finish/)).toBeNull();
  expect(within(screen.getByRole("tabpanel")).queryByRole("progressbar")).toBeNull();
  // Nothing turns on the tab while it only waits.
  expect(screen.getByRole("tab", { name: /Transcript/ }).querySelector(".animate-spin")).toBeNull();
});

it("shows them while the meeting is transcribed, with how far that is", async () => {
  const { words } = await open("m-processing", /Quarterly risk committee/);
  expect(within(words).getAllByRole("listitem").length).toBeGreaterThan(0);
  expect(screen.getByRole("status").parentElement).toHaveTextContent("Transcribing · 42%");
  expect(screen.queryByText(/Transcribing on this Mac/)).toBeNull();
  expect(within(screen.getByRole("tabpanel")).queryByRole("progressbar")).toBeNull();
  expect(screen.getByRole("tab", { name: /Transcript/ }).querySelector(".animate-spin")).not.toBeNull();
});

it("keeps them when the transcription failed, with the reason and Try again", async () => {
  const { user, words } = await open("m-failed", /Customer interview/);
  expect(within(words).getByText("We agreed on the budget.")).toBeVisible();
  expect(screen.getByRole("status")).toHaveTextContent(
    "Draft, as heard while recording. The final version could not be written.",
  );
  expect(screen.getByText(/There wasn't enough free memory/)).toBeVisible();
  expect(screen.queryByText("Transcription failed")).toBeNull();
  await user.click(button("Try again"));
  await waitFor(() => expect(backend.state.jobs.find((j) => j.id === "j-failed")?.state).toBe("queued"));
  // Still there while it waits again.
  expect(screen.getByText("We agreed on the budget.")).toBeVisible();
});

it("keeps them when the transcription was cancelled", async () => {
  await open("m-cancelled", /Design critique/);
  expect(screen.getByRole("status")).toHaveTextContent("The final version was cancelled.");
  expect(button("Try again")).toBeEnabled();
});

it("says what it always said for a meeting without such words", async () => {
  const user = await renderApp();
  await openMeeting(user, /Hiring panel/);
  expect(await screen.findByText("Waiting to transcribe")).toBeVisible();
  expect(screen.queryByRole("list", { name: "Spoken so far" })).toBeNull();
});

it("gives way to the transcript once it is written", async () => {
  await open("m-queued", /Hiring panel/);
  const written = Object.assign(meeting("m-queued"), { status: "ready" as const });
  backend.state.transcripts.set("m-queued", { ...makeTranscript(meeting("m-ready")), meeting: written });
  backend.state.savedWords.delete("m-queued");
  act(() => bus.emit("meetings-changed", null));
  expect(await screen.findByRole("list", { name: "Transcript" })).toBeVisible();
  expect(screen.queryByText(/^Draft/)).toBeNull();
  expect(screen.queryByText("We agreed on the budget.")).toBeNull();
});
