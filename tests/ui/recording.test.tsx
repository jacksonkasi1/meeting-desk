import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { go, startRecording } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

async function start(scenario?: Parameters<typeof renderApp>[0]) {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: "Start Recording" }));
  return user;
}

const setup = /^Microphone and language/;

async function openSetup(scenario: Parameters<typeof renderApp>[0] = "recording") {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await user.click(button(setup));
  const panel = within(await screen.findByRole("dialog", { name: "Microphone and language" }));
  await panel.findByRole("checkbox", { name: /MacBook Pro/ });
  return { user, panel };
}

const builtin = { deviceId: "builtin", separateChannels: false, participant: null };
const usb = { deviceId: "usb", separateChannels: false, participant: null };
const computer = { deviceId: "computer-sound", separateChannels: false, participant: null };

it("records at once with the usual microphone, language and a title", async () => {
  await start();
  expect(await screen.findByRole("timer")).toBeVisible();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(backend.called("start_recording")).toEqual([
    { title: expect.stringMatching(/ meeting, /), sources: [builtin, computer], language: null },
  ]);
  expect(button("Microphone and language: MacBook Pro Microphone, Auto-detect")).toBeEnabled();
});

it("remembers the microphones and the default language", async () => {
  const user = await renderApp("default", () => {
    backend.state.settings.sources = [{ ...builtin, deviceId: "unplugged" }, usb];
    backend.state.settings.defaultLanguage = "ta";
  });
  await user.click(await screen.findByRole("button", { name: "Start Recording" }));
  await screen.findByRole("timer");
  expect(backend.called("start_recording")[0]).toMatchObject({ sources: [usb, computer], language: "ta" });
});

it("starts only one recording however often it is asked", async () => {
  await renderApp();
  act(() => {
    startRecording();
    startRecording();
  });
  await screen.findByRole("timer");
  act(startRecording);
  expect(backend.called("start_recording")).toHaveLength(1);
});

it("asks for permission and carries on by itself", async () => {
  await start("mic-new");
  expect(await screen.findByRole("timer")).toBeVisible();
  expect(backend.called("request_mic_permission")).toHaveLength(1);
});

it("does not start behind another screen's back once permission is given", async () => {
  await renderApp("mic-new");
  act(startRecording);
  act(() => go({ name: "settings" }));
  await waitFor(() => expect(useStarting.getState().phase).toBe("idle"));
  expect(backend.called("start_recording")).toHaveLength(0);
});

it("explains a refused permission and tries again", async () => {
  const user = await start("mic-denied");
  await user.click(await screen.findByRole("button", { name: "Open System Settings" }));
  expect(backend.called("open_mic_settings")).toHaveLength(1);
  expect(backend.called("start_recording")).toHaveLength(0);
  backend.state.permission = "granted";
  await user.click(button("Try Again"));
  expect(await screen.findByRole("timer")).toBeVisible();
});

it("says when no microphone is connected", async () => {
  await start("mic-none");
  expect(await screen.findByRole("alert")).toHaveTextContent("No microphone is connected.");
  expect(button("Try Again")).toBeEnabled();
});

it("explains a failed start and tries again", async () => {
  const user = await renderApp();
  backend.failNext("start_recording", { code: "device_unavailable", message: "The microphone is in use.", action: "Close the other app." });
  await user.click(await screen.findByRole("button", { name: "Start Recording" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The microphone is in use. Close the other app.");
  await user.click(button("Try Again"));
  expect(await screen.findByRole("timer")).toBeVisible();
});

it("records without a speech model and says what is missing", async () => {
  const user = await start("no-model");
  expect(await screen.findByText(/add a speech model/)).toBeVisible();
  expect(screen.getByText(/this recording is lost/)).toBeVisible();
  await user.click(button("Open AI Models"));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
});

it("changes the language while recording", async () => {
  const { user, panel } = await openSetup();
  await user.click(panel.getByRole("button", { name: "Language: Auto-detect" }));
  await user.click(await screen.findByRole("option", { name: "Tamil" }));
  await waitFor(() => expect(backend.called("set_recording_language")).toEqual([{ language: "ta" }]));
  expect(await panel.findByRole("button", { name: "Language: Tamil" })).toBeVisible();
});

it("changes the microphones and their options while recording", async () => {
  const { user, panel } = await openSetup();
  await user.click(panel.getByRole("checkbox", { name: /USB audio/ }));
  await waitFor(() => expect(backend.state.recording?.sources).toEqual([builtin, usb, computer]));
  await user.click(panel.getByRole("checkbox", { name: /MacBook Pro/ }));
  await waitFor(() => expect(backend.state.recording?.sources).toEqual([usb, computer]));
  await user.click(panel.getByRole("button", { name: "Advanced" }));
  await user.type(panel.getByLabelText(/Participant name/), "Meera");
  // Reopening the microphone for every letter would leave gaps.
  expect(backend.called("set_recording_sources")).toHaveLength(2);
  await user.keyboard("{Escape}");
  await waitFor(() => expect(backend.state.recording?.sources).toEqual([{ ...usb, participant: "Meera" }, computer]));
  expect(await screen.findByRole("button", { name: /USB audio interface, Auto-detect/ })).toBeVisible();
});

it("keeps the old choice and says why when a change fails", async () => {
  const { user, panel } = await openSetup();
  backend.failNext("set_recording_sources", { code: "device_unavailable", message: "The microphone is in use.", action: null });
  await user.click(panel.getByRole("checkbox", { name: /Headset/ }));
  expect(await panel.findByRole("alert")).toHaveTextContent("The microphone is in use.");
  expect(panel.getByRole("checkbox", { name: /Headset/ })).not.toBeChecked();
  await user.click(panel.getByRole("checkbox", { name: /MacBook Pro/ }));
  expect(await panel.findByText(/needs a microphone/)).toBeVisible();
  expect(panel.getByRole("checkbox", { name: /MacBook Pro/ })).toBeChecked();
});

it("says when no sound arrives and offers another microphone", async () => {
  const user = await start("mic-silent");
  await screen.findByRole("timer");
  const status = useRecording.getState().status;
  if (!status) throw new Error("Nothing is being recorded");
  // Its clock is moved by hand, so that a busy Mac makes no difference.
  const at = (elapsedMs: number) =>
    act(() => {
      backend.state.recording = null;
      useRecording.getState().apply({ ...status, elapsedMs });
    });
  at(status.elapsedMs + 1000);
  expect(screen.queryByText(/No sound is coming/)).toBeNull();
  at(status.elapsedMs + 9000);
  expect(screen.getByText(/No sound is coming from MacBook Pro Microphone/)).toBeVisible();
  await user.click(button("Change Microphone"));
  expect(await screen.findByRole("dialog", { name: "Microphone and language" })).toBeVisible();
});

it("pauses, resumes and stops, then opens the meeting", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await user.click(button("Pause"));
  expect(await screen.findByRole("button", { name: "Resume" })).toBeEnabled();
  await user.click(button("Resume"));
  await user.click(await screen.findByRole("button", { name: "Stop Recording" }));
  expect(await screen.findByText("Waiting to transcribe")).toBeVisible();
  expect(screen.getByRole("heading", { name: /Board preparation/ })).toBeVisible();
});

it("stays reachable from every screen and leaves when stopped elsewhere", async () => {
  const user = await renderApp("recording");
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(await screen.findByRole("timer")).toBeVisible();
  // As when it is stopped from the menu bar.
  await act(() => backend.invoke("stop_recording", {}));
  expect(await screen.findByText("Waiting to transcribe")).toBeVisible();
});

it("shows the three meeting tabs in order, opens on Transcript, and preserves the tab on stop", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
    "My thoughts",
    "Transcript",
    "Summary",
  ]);
  expect(screen.getByRole("tab", { name: "Transcript" })).toHaveAttribute("aria-selected", "true");
  await user.click(screen.getByRole("tab", { name: "Summary" }));
  expect(screen.getByText("Your summary is written after you stop")).toBeVisible();
  expect(button("Summarise so far")).toBeVisible();
  await user.click(await screen.findByRole("button", { name: "Stop Recording" }));
  expect(await screen.findByRole("tab", { name: "Summary" })).toHaveAttribute("aria-selected", "true");
});

it("shows the inline ask field in the floating bar and hides it while the Assistant is open", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(screen.getByRole("textbox", { name: "Ask anything" })).toBeVisible();
  expect(button("What did I miss?")).toBeVisible();
  await user.click(button("What did I miss?"));
  expect(await screen.findByRole("complementary", { name: "Assistant" })).toBeVisible();
  expect(screen.queryByRole("textbox", { name: "Ask anything" })).toBeNull();
});

it("turns the mic control to warning colour and shows warnings", async () => {
  const user = await renderApp("warnings");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(button(setup)).toHaveClass("bg-warn-soft");
  expect(screen.getByText(/less than 2 GB free/)).toBeVisible();
  expect(screen.getByText(/USB audio interface was disconnected/)).toBeVisible();
});

it("toggles side-by-side thoughts with the button on wide pages", async () => {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  const toggle = button("Show side by side");
  expect(toggle).toHaveAttribute("aria-pressed", "false");
  await user.click(toggle);
  expect(toggle).toHaveAttribute("aria-pressed", "true");
  expect(await screen.findByRole("region", { name: "My thoughts" })).toBeVisible();
});

it("renames the recording in place", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await user.click(button(/Rename/));
  await user.clear(screen.getByRole("textbox", { name: "Meeting title" }));
  await user.keyboard("Board prep, part 2{Enter}");
  expect(await screen.findByRole("heading", { name: /part 2/ })).toBeVisible();
});

it("says when it is paused or saving, and locks the buttons while saving", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await user.click(button("Pause"));
  expect(await screen.findByText("Nothing is recorded until you resume.")).toBeVisible();
  const status = backend.state.recording;
  if (!status) throw new Error("Nothing is recording");
  status.phase = "stopping";
  expect(await screen.findByRole("button", { name: "Saving…" })).toBeDisabled();
});
