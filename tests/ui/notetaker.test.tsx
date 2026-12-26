import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it } from "vitest";
import "@/features/notes/editor/notes-editor";
import { microphonesOf } from "@/lib/sources";
import { Notetaker } from "@/features/notetaker/notetaker";
import { backend } from "./mock/backend";
import { refused } from "./window-access";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";

const button = (name: string | RegExp) => screen.findByRole("button", { name });
const tab = (name: string) => screen.findByRole("tab", { name });

async function show(scenario: Scenario = "live") {
  history.replaceState(null, "", "/notetaker.html");
  backend.reset(scenario);
  const user = userEvent.setup();
  render(<Notetaker />);
  return user;
}

it("records when it is opened, unless a recording runs", async () => {
  await show("default");
  await button("Stop Recording");
  expect(backend.called("start_recording")).toHaveLength(1);
  await act(async () => bus.emit("window-opened"));
  await waitFor(() => expect(backend.called("recording_status").length).toBeGreaterThan(1));
  expect(backend.called("start_recording")).toHaveLength(1);
});

it("leaves a recording that runs alone", async () => {
  await show();
  expect(await screen.findByRole("heading", { name: "Board preparation" })).toBeVisible();
  expect(backend.called("start_recording")).toHaveLength(0);
});

it("says why it does not record", async () => {
  await show("mic-denied");
  expect(await screen.findByText(/Microphone access is off/)).toBeVisible();
  expect(screen.queryByRole("textbox", { name: "Ask anything" })).toBeNull();
});

it("mutes the microphone beside Pause and Stop", async () => {
  const user = await show();
  await user.click(await button("Mute microphone"));
  expect(await button("Unmute microphone")).toHaveAttribute("aria-pressed", "true");
  expect(await screen.findByText(/Your microphone is muted/)).toBeVisible();
  await user.click(await button("Unmute"));
  expect(await button("Mute microphone")).toHaveAttribute("aria-pressed", "false");
  expect(backend.called("set_recording_muted")).toEqual([{ muted: true }, { muted: false }]);
  expect(refused("notetaker")).toEqual([]);
});

it("pauses, stops, and stays with the meeting", async () => {
  const user = await show();
  await user.click(await button("Pause"));
  await user.click(await button("Resume"));
  await user.click(await button("Stop Recording"));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Stop Recording" })).toBeNull());
  expect(await screen.findByRole("heading", { name: "Board preparation" })).toBeVisible();
  await user.click(await tab("Transcript"));
  expect(await screen.findByText("Draft. The final version is on its way.")).toBeVisible();
  await user.click(await button("Open in Meeting Desk"));
  await waitFor(() => expect(backend.called("open_main")).toEqual([{ route: "transcript/m-live" }]));
  expect(backend.called("close_window")).toHaveLength(1);
});

it("opens the recording of the main window, and closes without stopping it", async () => {
  const user = await show();
  await screen.findByRole("heading", { name: "Board preparation" });
  await user.click(await button("Open in Meeting Desk"));
  await waitFor(() => expect(backend.called("close_window")).toHaveLength(1));
  expect(backend.called("open_main")).toEqual([{ route: "recording" }]);
  await act(async () => bus.emit("window-closed"));
  expect(backend.called("stop_recording")).toHaveLength(0);
});

it("answers a question above the field, with the meeting still in view", async () => {
  const user = await show();
  await user.type(await screen.findByRole("textbox", { name: "Ask anything" }), "Who is late?{Enter}");
  await waitFor(() => expect(backend.called("ask_assistant")).toHaveLength(1));
  expect(await screen.findByRole("region", { name: "Quick chat" })).toBeVisible();
  expect(await tab("My notes")).toBeVisible();
  await user.click(await button("Open the full chat"));
  await user.click(await button("Back to the meeting"));
  expect(await tab("My notes")).toBeVisible();
});

it("uses only what this window may do", async () => {
  const user = await show();
  for (const name of ["Transcript", "Summary", "My notes"]) await user.click(await tab(name));
  await user.click(await button("Stop Recording"));
  for (const name of ["Transcript", "Summary"]) await user.click(await tab(name));
  const refused = ["get_notices", "early_notices", "save_summary_document", "quick_notes_of", "update_settings"];
  expect(backend.calls.map(({ command }) => command).filter((command) => refused.includes(command))).toEqual([]);
});

it("adds the other people on a call without touching the settings", async () => {
  history.replaceState(null, "", "/notetaker.html");
  backend.reset("live");
  const { recording } = backend.state;
  if (recording) recording.sources = microphonesOf(recording.sources);
  const user = userEvent.setup();
  render(<Notetaker />);
  await user.click(await button("Record Them"));
  await waitFor(() => expect(backend.called("set_recording_sources")).toHaveLength(1));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Record Them" })).toBeNull());
});

it("is among the other windows unless it is pinned, and remembers that", async () => {
  const user = await show();
  await screen.findByRole("heading", { name: "Board preparation" });
  const pin = await button("Keep on top");
  expect(pin).toHaveAttribute("aria-pressed", "false");
  await user.click(pin);
  await waitFor(() => expect(backend.called("keep_notetaker_on_top")).toEqual([{ on: true }]));
  const pinned = await button("Stop keeping on top");
  expect(pinned).toHaveAttribute("aria-pressed", "true");
  expect(backend.state.settings.floating.notetakerOnTop).toBe(true);
  await user.click(pinned);
  await waitFor(() => expect(backend.called("keep_notetaker_on_top")).toEqual([{ on: true }, { on: false }]));
  expect(await button("Keep on top")).toHaveAttribute("aria-pressed", "false");
});

it("opens pinned when that was chosen before", async () => {
  history.replaceState(null, "", "/notetaker.html");
  backend.reset("live");
  backend.state.settings.floating.notetakerOnTop = true;
  render(<Notetaker />);
  expect(await button("Stop keeping on top")).toHaveAttribute("aria-pressed", "true");
  expect(backend.called("keep_notetaker_on_top")).toHaveLength(0);
});

// Rust refuses the rest to this window, so in the app it would fail.
afterEach(() => {
  expect(refused("notetaker")).toEqual([]);
});
