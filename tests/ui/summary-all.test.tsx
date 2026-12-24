import { act, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { startRecording } from "@/stores/nav";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { setBacklog } from "./mock/commands-summary";
import { button, renderApp } from "./render-app";

const offer = (words: string | RegExp) => screen.findByText(words);
const shown = () => screen.queryByText(/no summary yet|Summarising your meetings/);
const change = (missing: number, waiting = 0) =>
  act(async () => void setBacklog(backend.state, { missing, waiting }));

it("summarises every older meeting with one click, and can be stopped", async () => {
  const user = await renderApp("summaries-missing");
  await offer("12 meetings have no summary yet");
  await user.click(button("Summarise all"));
  await offer("Summarising your meetings: 12 left");
  expect(backend.called("summarize_all")).toHaveLength(1);

  await change(0, 9);
  await offer("Summarising your meetings: 9 left");
  await user.click(button("Stop summarising"));
  await offer("9 meetings have no summary yet");
  expect(backend.called("cancel_summarize_all")).toHaveLength(1);

  await change(0);
  await waitFor(() => expect(shown()).toBeNull());
});

it("speaks of a single meeting as one", async () => {
  await renderApp("default", () => void (backend.state.backlog = { missing: 1, waiting: 0 }));
  await offer("1 meeting has no summary yet");
  expect(button("Summarise")).toBeVisible();
});

it("says nothing when there is nothing to do", async () => {
  await renderApp();
  await screen.findByRole("button", { name: "Vendor onboarding review" });
  await waitFor(() => expect(backend.called("summary_backlog")).not.toHaveLength(0));
  expect(shown()).toBeNull();
});

it("leads to the models when there is none for summaries", async () => {
  const user = await renderApp("no-summary-model", () => void (backend.state.backlog = { missing: 3, waiting: 0 }));
  await offer("3 meetings have no summary yet");
  await user.click(await screen.findByRole("button", { name: "Open AI Models" }));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
  expect(backend.called("summarize_all")).toHaveLength(0);
});

it("stays out of folders and searches", async () => {
  const user = await renderApp("summaries-missing");
  await offer(/no summary yet/);
  await user.type(screen.getByRole("searchbox"), "vendor");
  await waitFor(() => expect(shown()).toBeNull());
  await user.clear(screen.getByRole("searchbox"));
  await offer(/no summary yet/);
  await user.click(screen.getByRole("button", { name: "Risk committee" }));
  expect(shown()).toBeNull();
});

it("stays hidden, and is still found in Settings", async () => {
  const user = await renderApp("summaries-missing");
  await offer(/no summary yet/);
  await user.click(button("Hide"));
  expect(shown()).toBeNull();
  await change(13);
  await waitFor(() => expect(shown()).toBeNull());

  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Recording" }));
  await offer("13 meetings have no summary yet");
  await user.click(button("Summarise all"));
  await offer("Summarising your meetings: 13 left");
  // On its way, it is shown with the meetings all the same.
  await user.click(button("Meetings"));
  await offer("Summarising your meetings: 13 left");
});

it("says that a recording comes first", async () => {
  await renderApp("summaries-running");
  await offer(/9 left/);
  await act(async () => startRecording());
  await act(async () => void bus.emit("navigate", "/meetings"));
  await offer("9 summaries to write after the recording");
});

it("does not ask again at every step of a summary", async () => {
  await renderApp("summaries-running");
  await offer(/9 left/);
  const before = backend.called("summary_backlog").length;
  await act(async () => {
    for (let i = 0; i < 50; i++) bus.emit("summaries-changed");
    await new Promise((done) => setTimeout(done, 700));
  });
  expect(backend.called("summary_backlog").length - before).toBe(1);
});
