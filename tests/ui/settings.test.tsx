import { screen, waitFor, within } from "@testing-library/react";
import axe from "axe-core";
import { expect, it } from "vitest";
import { useSettings } from "@/stores/settings";
import type { Settings } from "@/types";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

type User = Awaited<ReturnType<typeof renderApp>>;
type Tab = "General" | "Recording" | "Privacy" | "Storage";

async function openSettings(tab: Tab, scenario?: Scenario) {
  const user = await renderApp(scenario);
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: tab }));
  return user;
}

async function openAdvanced(tab: Tab, scenario?: Scenario) {
  const user = await openSettings(tab, scenario);
  await user.click(button("Advanced"));
  return user;
}

async function pick(user: User, label: string, option: string) {
  await user.click(screen.getByRole("combobox", { name: label }));
  await user.click(await screen.findByRole("option", { name: option }));
}

const toggle = (user: User, name: string) => user.click(screen.getByRole("switch", { name }));
const saved = (expected: Partial<Settings>) =>
  waitFor(() => expect(backend.state.settings).toMatchObject(expected));

it("lists its sections", async () => {
  await openSettings("General");
  expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
    "General",
    "Recording",
    "Dictation",
    "Writing",
    "Dictionary",
    "Privacy",
    "Storage",
    "AI apps",
  ]);
});

it("saves the general settings and shows the version", async () => {
  const user = await openSettings("General");
  await pick(user, "Appearance", "Dark");
  await toggle(user, "Open at login");
  await toggle(user, "Keep running in the menu bar");
  await saved({
    appearance: "dark",
    startAtLogin: true,
    closeToMenuBar: false,
  });
  expect(screen.getByText("Version 0.1.0")).toBeVisible();
});

it("saves the microphones, language and live transcript", async () => {
  const user = await openSettings("Recording");
  await user.click(await screen.findByRole("checkbox", { name: /Headset/ }));
  await user.click(button("Language: Auto-detect"));
  await user.click(await screen.findByRole("option", { name: "Tamil" }));
  await toggle(user, "Live transcript");
  await saved({ defaultLanguage: "ta", liveTranscript: false });
  expect(backend.state.settings.sources.map((s) => s.deviceId)).toEqual(["builtin", "headset"]);
});

it("tests the microphones and stops", async () => {
  const user = await openSettings("Recording");
  await screen.findByRole("checkbox", { name: /MacBook/ });
  await user.click(button("Test Microphones"));
  await waitFor(() => expect(backend.called("start_mic_test")).toHaveLength(1));
  await user.click(button("Stop Test"));
  await waitFor(() => expect(backend.called("stop_mic_test")).toHaveLength(1));
});

it("does not test the microphones during a recording", async () => {
  await openSettings("Recording", "recording");
  await screen.findByRole("checkbox", { name: /MacBook/ });
  expect(button("Test Microphones")).toBeDisabled();
  expect(screen.getByText(/when you're not recording/)).toBeVisible();
});

it("asks for the microphone when it is not allowed yet", async () => {
  await openSettings("Recording", "mic-new");
  expect(await screen.findByRole("button", { name: "Allow microphone" })).toBeVisible();
});

it("says when the Mac cannot show live words", async () => {
  await openSettings("Recording", "live-off");
  expect(screen.getByRole("switch", { name: "Live transcript" })).toBeDisabled();
  expect(screen.getByText(/isn't powerful enough/)).toBeVisible();
});

it("keeps rare recording settings closed, and saves them", async () => {
  const user = await openSettings("Recording");
  expect(screen.queryByRole("switch", { name: "Hardware acceleration" })).toBeNull();
  await user.click(button("Advanced"));
  await toggle(user, "Hardware acceleration");
  await pick(user, "Free memory after use", "After 15 minutes");
  await pick(user, "Meetings to transcribe at the same time", "2");
  await saved({
    hardwareAcceleration: false,
    idleUnloadSeconds: 900,
    maxConcurrentJobs: 2,
  });
});

it("asks which languages are spoken without opening advanced settings", async () => {
  const user = await openSettings("Recording");
  await user.click(button("Clear"));
  await saved({ candidateLanguages: [] });
  await user.click(button("Languages you speak: Not chosen"));
  await user.click(await screen.findByRole("option", { name: "Tamil" }));
  await user.click(await screen.findByRole("option", { name: "English" }));
  await saved({ candidateLanguages: ["ta", "en"] });
});

it("lets earlier meetings go on only without a live transcript", async () => {
  const user = await openAdvanced("Recording");
  const earlier = screen.getByRole("switch", {
    name: /^Transcribe earlier meetings/,
  });
  expect(earlier).toBeDisabled();
  expect(earlier).not.toBeChecked();
  expect(screen.getByText(/wait while the live transcript is on/)).toBeVisible();
  await toggle(user, "Live transcript");
  await waitFor(() => expect(earlier).toBeEnabled());
  expect(earlier).toBeChecked();
  await user.click(earlier);
  await saved({ processWhileRecording: false });
});

it("keeps the options of each chosen microphone", async () => {
  const user = await openAdvanced("Recording");
  await user.click(await screen.findByRole("checkbox", { name: /USB/ }));
  await user.click(
    await screen.findByRole("switch", {
      name: /USB audio interface separately/,
    }),
  );
  await waitFor(() =>
    expect(backend.state.settings.sources[1]).toMatchObject({
      deviceId: "usb",
      separateChannels: true,
    }),
  );
});

it("saves when recordings are deleted and says what that means", async () => {
  const user = await openSettings("Privacy");
  await pick(user, "Delete recordings", "After transcription");
  await saved({ retention: "after_transcription" });
  expect(screen.getByText(/can't play the audio/)).toBeVisible();
});

it("deletes transcripts only after a confirmation", async () => {
  const user = await openSettings("Privacy");
  expect(screen.getByText(/Permanently deletes the whole meeting/)).toBeVisible();
  await pick(user, "Delete transcripts", "After 90 days");
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText(/You can't undo this/)).toBeVisible();
  expect(backend.state.settings.transcriptRetentionDays).toBeNull();
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(backend.state.settings.transcriptRetentionDays).toBeNull();

  await pick(user, "Delete transcripts", "After 90 days");
  await user.click(await screen.findByRole("button", { name: "Delete Old Transcripts" }));
  await saved({ transcriptRetentionDays: 90 });
  // Keeping them longer deletes nothing, so nothing is asked.
  await pick(user, "Delete transcripts", "After 365 days");
  await saved({ transcriptRetentionDays: 365 });
});

it("blocks the internet", async () => {
  const user = await openSettings("Privacy");
  await toggle(user, "Block internet access");
  await saved({ blockNetwork: true });
});

it("shows and changes where recordings are kept", async () => {
  const user = await openSettings("Storage");
  expect(await screen.findByText("212 GB")).toBeVisible();
  await user.click(button("Choose Folder…"));
  expect(await screen.findByText("/Volumes/Secure/Meetings")).toBeVisible();
});

it("warns about a missing disk without opening Advanced", async () => {
  await openSettings("Storage", "disk-missing");
  expect(screen.getByRole("alert")).toHaveTextContent(/isn't available.*can't record/);
});

it("says what memory only risks before and after it is chosen", async () => {
  const user = await openAdvanced("Privacy");
  expect(screen.getByText(/a recording is lost if the app stops/)).toBeVisible();
  await pick(user, "After a crash", "Memory only");
  await saved({ recovery: "memory_only" });
  expect(await screen.findByText(/that recording is lost and can't be recovered/)).toBeVisible();
});

it("describes the Mac under Advanced", async () => {
  await openAdvanced("Privacy");
  const { info } = useSettings.getState();
  expect(screen.getByText("Chip").nextSibling).toHaveTextContent(info?.chip ?? "");
});

it("shows the Calendar of the Mac only when it is asked for, and lets macOS ask", async () => {
  const user = await openSettings("General");
  const calendar = screen.getByRole("switch", { name: "Show events from your Mac's Calendar" });
  expect(calendar).not.toBeChecked();
  expect(backend.called("calendar_permission")).toEqual([]);
  await user.click(calendar);
  await waitFor(() => expect(backend.state.settings.macCalendar).toBe(true));
  await waitFor(() => expect(backend.called("request_calendar_permission")).toHaveLength(1));
  await user.click(calendar);
  await waitFor(() => expect(backend.state.settings.macCalendar).toBe(false));
});

it.each<Tab>(["General", "Recording", "Privacy"])(
  "%s has no accessibility problems",
  async (tab) => {
    const user = await openSettings(tab);
    if (tab !== "General") await user.click(button("Advanced"));
    const { violations } = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false } },
    });
    expect(violations.map((v) => v.id)).toEqual([]);
  },
);

it("saves whether meetings are summarised and named automatically", async () => {
  const user = await openSettings("Recording");
  expect(screen.queryByText(/once you choose a model/)).toBeNull();
  await toggle(user, "Summarise meetings automatically");
  await toggle(user, "Name meetings automatically");
  await saved({ autoSummary: false, autoTitle: false });
  expect(screen.getByText(/A title you typed always stays/)).toBeVisible();
});

it("says what automatic summaries wait for, and leads there", async () => {
  const user = await openSettings("Recording", "no-summary-model");
  expect(await screen.findByText("This starts once you choose a model for summaries.")).toBeVisible();
  await user.click(button("Open AI Models"));
  expect(await screen.findByRole("region", { name: "Summaries and Assistant" })).toBeVisible();
});

it("keeps the sections in place beside what scrolls", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  const tab = await screen.findByRole("tab", { name: "General" });
  expect(tab.closest(".overflow-y-auto")).toBeNull();
  tab.focus();
  await user.keyboard("{ArrowDown}");
  expect(screen.getByRole("tab", { name: "Recording" })).toHaveFocus();
});
