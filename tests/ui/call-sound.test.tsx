import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { LevelHistory, levelFraction } from "@/lib/level-history";
import { computerSource, newSource } from "@/lib/sources";
import { useRecording } from "@/stores/recording";
import type { RecordingStatus, TrackSource } from "@/types";
import { backend } from "./mock/backend";
import { makeRecording, type Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const builtin = newSource("builtin");
const usb = newSource("usb");
const computer = computerSource();
const MISSING = /other people on your call aren't being recorded/;
const SWITCH = "Other people on the call";
const ROW = "Record the other people on calls";

async function record(prepare?: () => void, scenario?: Scenario) {
  const user = await renderApp(scenario, prepare);
  await user.click(await screen.findByRole("button", { name: "Start Recording" }));
  await screen.findByRole("timer");
  return user;
}

async function openSetup(user: Awaited<ReturnType<typeof renderApp>>) {
  await user.click(button(/^Microphone and language/));
  const panel = within(await screen.findByRole("dialog", { name: "Microphone and language" }));
  await panel.findByRole("checkbox", { name: /MacBook Pro/ });
  return panel;
}

async function openSettings(prepare?: () => void) {
  const user = await renderApp("default", prepare);
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Recording" }));
  return user;
}

const started = () => backend.called("start_recording")[0]?.sources as TrackSource[];
const recorded = (sources: TrackSource[]) =>
  waitFor(() => expect(backend.state.recording?.sources).toEqual(sources));

it("records the call beside the microphone and names both", async () => {
  const user = await record();
  expect(started()).toEqual([builtin, computer]);
  const control = button("Microphone and language: MacBook Pro Microphone, Auto-detect");
  expect(control).toBeEnabled();
  expect(control).toHaveAccessibleDescription(/Call and computer sound is recorded too/);
  const panel = await openSetup(user);
  expect(panel.getByRole("meter", { name: /MacBook Pro Microphone/ })).toBeVisible();
  expect(panel.getByRole("meter", { name: "Call and computer sound level" })).toBeVisible();
  expect(screen.queryByText(MISSING)).toBeNull();
});

it("asks to record the call once, then starts by itself", async () => {
  await record(() => (backend.state.computerPermission = "not_determined"));
  expect(backend.called("request_computer_sound_permission")).toHaveLength(1);
  expect(started()).toEqual([builtin, computer]);
});

it("records with the microphone when the call is refused, and says so", async () => {
  const user = await record(undefined, "call-denied");
  expect(started()).toEqual([builtin]);
  expect(await screen.findByText(MISSING)).toBeVisible();
  await user.click(await screen.findByRole("button", { name: "Open System Settings" }));
  expect(backend.called("open_computer_sound_settings")).toHaveLength(1);
});

it("records with the microphone when the permission cannot be read, and adds the call later", async () => {
  const user = await record(() =>
    backend.failNext("computer_sound_permission", { code: "internal", message: "No answer.", action: null }),
  );
  expect(started()).toEqual([builtin]);
  await user.click(await screen.findByRole("button", { name: "Record Them" }));
  await recorded([builtin, computer]);
  await waitFor(() => expect(screen.queryByText(MISSING)).toBeNull());
});

it("neither asks nor warns when the setting is off", async () => {
  await record(() => {
    backend.state.settings.computerSound = false;
    backend.state.computerPermission = "not_determined";
  });
  expect(started()).toEqual([builtin]);
  expect(backend.called("request_computer_sound_permission")).toHaveLength(0);
  expect(screen.queryByText(MISSING)).toBeNull();
});

it("leaves the call out and adds it again while recording", async () => {
  const user = await record();
  const panel = await openSetup(user);
  await user.click(panel.getByRole("switch", { name: SWITCH }));
  await recorded([builtin]);
  await waitFor(() => expect(backend.state.settings.computerSound).toBe(false));
  await waitFor(() => expect(panel.getByRole("switch", { name: SWITCH })).not.toBeChecked());
  expect(screen.queryByText(MISSING)).toBeNull();

  backend.state.computerPermission = "not_determined";
  await user.click(panel.getByRole("switch", { name: SWITCH }));
  await recorded([builtin, computer]);
  await waitFor(() => expect(backend.state.settings.computerSound).toBe(true));
  expect(backend.called("request_computer_sound_permission")).toHaveLength(1);
});

it("explains a refusal beside the switch, which can be turned off again", async () => {
  const user = await record(() => (backend.state.settings.computerSound = false), "call-denied");
  const panel = await openSetup(user);
  await user.click(panel.getByRole("switch", { name: SWITCH }));
  expect(await panel.findByText(/Access to your Mac's sound is off/)).toBeVisible();
  expect(backend.called("set_recording_sources")).toHaveLength(0);
  await user.click(panel.getByRole("switch", { name: SWITCH }));
  await waitFor(() => expect(panel.queryByText(/Access to your Mac's sound is off/)).toBeNull());
});

it("keeps the call when the microphone changes, but never records it alone", async () => {
  const user = await record();
  const panel = await openSetup(user);
  await user.click(panel.getByRole("checkbox", { name: /USB audio/ }));
  await recorded([builtin, usb, computer]);
  await user.click(panel.getByRole("checkbox", { name: /MacBook Pro/ }));
  await recorded([usb, computer]);
  await user.click(panel.getByRole("checkbox", { name: /USB audio/ }));
  expect(await panel.findByText(/needs a microphone/)).toBeVisible();
  expect(backend.state.recording?.sources).toEqual([usb, computer]);
  expect(backend.state.settings.sources).toEqual([usb]);
});

/** A moment of a recording in which only the named tracks pick up sound. */
const moment = (elapsedMs: number, heard: string[]): RecordingStatus => {
  const status = makeRecording("Call", [builtin, computer]);
  const levels = status.levels.map((l) => ({ ...l, silent: !heard.includes(l.label) }));
  return { ...status, elapsedMs, levels };
};

async function show(heard: string[]) {
  await record();
  act(() => {
    backend.state.recording = null; // Stops the mock's own updates.
    useRecording.setState(useRecording.getInitialState(), true);
    for (const at of [0, 6000]) useRecording.getState().apply(moment(at, heard));
  });
}

it("does not warn when the computer is silent", async () => {
  await show(["MacBook Pro Microphone"]);
  expect(button(/^Microphone and language/)).toHaveAccessibleDescription(/Call and computer sound/);
  expect(screen.queryByText(/No sound/)).toBeNull();
});

it("warns about a dead microphone although the call is heard", async () => {
  await show(["Computer sound"]);
  expect(screen.getByText(/No sound is coming from MacBook Pro Microphone\. Check that it isn't/)).toBeVisible();
});

it("draws whichever is louder, the call or the microphone", () => {
  const history = new LevelHistory();
  const { levels } = makeRecording("Call", [builtin, computer]);
  history.add(levels.map((l, index) => ({ ...l, rmsDb: index === 1 ? -20 : -50 })));
  expect(history.values).toEqual([levelFraction(-20)]);
});

it("turns the call off in Settings and explains a missing permission", async () => {
  const user = await openSettings(() => (backend.state.computerPermission = "not_determined"));
  await user.click(await screen.findByRole("button", { name: "Allow computer sound" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Allow computer sound" })).toBeNull());
  expect(backend.called("request_computer_sound_permission")).toHaveLength(1);
  await user.click(screen.getByRole("switch", { name: ROW }));
  await waitFor(() => expect(backend.state.settings.computerSound).toBe(false));
});

it("leads to System Settings from the settings row, only while it is on", async () => {
  const user = await openSettings(() => (backend.state.computerPermission = "denied"));
  await user.click(await screen.findByRole("button", { name: "Open System Settings" }));
  expect(backend.called("open_computer_sound_settings")).toHaveLength(1);
  await user.click(screen.getByRole("switch", { name: ROW }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull());
});
