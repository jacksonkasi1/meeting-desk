import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { useImports } from "@/stores/imports";
import { useNav } from "@/stores/nav";
import type { Job, SummaryState } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { setSummary } from "./mock/commands-summary";
import { button, openTranscript, renderApp } from "./render-app";

const COVER = "Drop audio to add it";
const drag = (over: boolean) => act(async () => bus.emit("audio-drag", over));
const drop = (...names: string[]) =>
  act(async () => bus.emit("audio-dropped", names.map((name) => `/Users/me/${name}`)));
const group = () => screen.getByRole("region", { name: "Files being added" });
const rows = () => within(group()).getAllByRole("listitem").map((row) => row.textContent);
const row = (name: string) => within(group()).getByText(name).closest("li") as HTMLElement;
const heading = () => within(group()).getByRole("heading").textContent;
const calls = () => backend.called("import_audio");
const imported = () => calls().map((a) => String(a.path).split("/").pop());
const meetingOf = (name: string) =>
  backend.state.meetings.findLast((m) => m.title === name.replace(/\.\w+$/, ""));

/** Changes the transcription of a file, as the backend would. */
const setJob = (name: string, change: Partial<Job>) =>
  act(async () => {
    const id = meetingOf(name)?.id;
    Object.assign(backend.state.jobs.findLast((j) => j.meetingId === id) ?? {}, change);
    bus.emit("jobs-changed");
  });
const setSummaryOf = (name: string, state: SummaryState) =>
  act(async () => setSummary(backend.state, meetingOf(name)?.id ?? "", { state }));

const realInvoke = backend.invoke;
afterEach(() => {
  backend.invoke = realInvoke;
});
const CORRUPTED = { code: "audio_corrupted", message: "The file can't be read.", action: null } as const;

/** Holds each import until it is released. */
function holdImports() {
  const invoke = backend.invoke.bind(backend);
  const waiting: (() => void)[] = [];
  backend.invoke = async (command, args) => {
    if (command === "import_audio") await new Promise<void>((resolve) => waiting.push(resolve));
    return invoke(command, args);
  };
  return () => act(async () => waiting.shift()?.());
}

it.each(["Meetings", "AI Models", "Settings"])("tints the window while files are over it: %s", async (name) => {
  const user = await renderApp();
  await user.click(within(screen.getByRole("navigation")).getByRole("button", { name }));
  await drag(true);
  expect(screen.getByText(COVER)).toBeVisible();
  await drag(false);
  expect(screen.queryByText(COVER)).toBeNull();
});

it("adds dropped files at once, in order, each once, with the usual language", async () => {
  await renderApp("default", () => (backend.state.settings.defaultLanguage = "ta"));
  await drag(true);
  await drop("one.m4a", "two.wav", "one.m4a");
  expect(screen.queryByText(COVER)).toBeNull();
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => expect(imported()).toEqual(["one.m4a", "two.wav"]));
  expect(calls()[0]).toMatchObject({ language: "ta", separateChannels: false });
  expect(heading()).toBe("Adding 2 files");
  expect(rows()).toEqual(["one.m4aWaiting", "two.wavWaiting"]);
  // Not listed a second time among the meetings.
  expect(screen.queryByRole("button", { name: "one" })).toBeNull();
  await drop("two.wav");
  expect(imported()).toHaveLength(2);
});

it("adds the files chosen with Import Audio, asking nothing else", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Import Audio" }));
  await waitFor(() => expect(imported()).toEqual(["site-visit.m4a", "follow-up.wav"]));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("follows a file until it is a normal meeting", async () => {
  await renderApp();
  await drop("one.m4a", "two.wav");
  await waitFor(() => expect(imported()).toHaveLength(2));
  await setJob("one.m4a", { state: "transcribing", progress: 0.42 });
  await waitFor(() => expect(row("one.m4a")).toHaveTextContent("Transcribing 42%"));
  await setSummaryOf("one.m4a", { kind: "waiting" });
  await setJob("one.m4a", { state: "completed", progress: 1 });
  await waitFor(() => expect(row("one.m4a")).toHaveTextContent("Waiting for summary"));
  await setSummaryOf("one.m4a", { kind: "writing", progress: null });
  await waitFor(() => expect(row("one.m4a")).toHaveTextContent("Writing summary"));
  await setSummaryOf("one.m4a", { kind: "idle" });
  expect(await screen.findByRole("button", { name: "one" })).toBeVisible();
  expect(rows()).toEqual(["two.wavWaiting"]);
  expect(within(group()).getByText("1 of 2 done")).toBeVisible();
  expect(within(group()).getByRole("progressbar", { name: "Adding 2 files" })).toHaveAttribute("aria-valuenow", "50");

  await setJob("two.wav", { state: "completed", progress: 1 });
  await waitFor(() => expect(screen.queryByRole("region", { name: "Files being added" })).toBeNull());
  expect(screen.getByRole("button", { name: "two" })).toBeVisible();
});

it("leaves a failed or deleted meeting to the list", async () => {
  await renderApp();
  await drop("one.m4a", "two.wav");
  await waitFor(() => expect(imported()).toHaveLength(2));
  await setJob("one.m4a", { state: "failed" });
  expect(await screen.findByRole("button", { name: "one" })).toBeVisible();
  await act(async () => {
    backend.state.jobs = backend.state.jobs.filter((j) => j.meetingId !== meetingOf("two.wav")?.id);
    bus.emit("jobs-changed");
  });
  await waitFor(() => expect(screen.queryByRole("region", { name: "Files being added" })).toBeNull());
});

it("keeps many files short, and opens the rest in place", async () => {
  const user = await renderApp();
  await drop(...Array.from({ length: 13 }, (_, i) => `${i + 1}.m4a`));
  await waitFor(() => expect(imported()).toHaveLength(13));
  expect(rows()).toHaveLength(4);
  await user.click(button("and 9 more"));
  expect(rows()).toHaveLength(13);
  await user.click(button("Show fewer"));
  expect(rows()).toHaveLength(4);
});

it("stops, changes the language for what has not started, and continues", async () => {
  const user = await renderApp();
  await drop("one.m4a", "two.wav", "three.mp3");
  await waitFor(() => expect(imported()).toHaveLength(3));
  await setJob("one.m4a", { state: "transcribing", progress: 0.1 });
  await user.click(button("Stop"));
  await waitFor(() => expect(row("two.wav")).toHaveTextContent("Not added"));
  expect(row("one.m4a")).toHaveTextContent("Transcribing 10%");
  expect(meetingOf("two.wav")).toBeUndefined();

  await user.click(button("Language and channels"));
  expect(screen.getByText("For the files that haven't started yet.")).toBeVisible();
  await user.click(button("Language: Auto-detect"));
  await user.click(await screen.findByRole("option", { name: "Tamil" }));
  await user.click(screen.getByRole("switch", { name: "Keep channels separate" }));
  expect(imported()).toHaveLength(3);
  await user.click(button("Continue"));
  await waitFor(() => expect(imported().slice(3)).toEqual(["two.wav", "three.mp3"]));
  expect(calls().slice(3).every((c) => c.language === "ta" && c.separateChannels)).toBe(true);
  // Only for these files.
  expect(backend.called("update_settings")).toHaveLength(0);
});

it("applies another language at once to files that wait, but not to a meeting someone used", async () => {
  const user = await renderApp();
  await drop("one.m4a", "two.wav", "three.mp3");
  await waitFor(() => expect(imported()).toHaveLength(3));
  backend.state.notes.set(meetingOf("two.wav")?.id ?? "", [{ kind: "text", text: "Mine" }]);
  Object.assign(meetingOf("three.mp3") ?? {}, { folderId: "f-risk" });
  await user.click(button("Language and channels"));
  await user.click(button("Language: Auto-detect"));
  await user.click(await screen.findByRole("option", { name: "Hindi" }));
  await waitFor(() => expect(calls()).toHaveLength(4));
  expect(calls()[3]).toMatchObject({ path: "/Users/me/one.m4a", language: "hi" });
  expect(backend.called("delete_meeting")).toHaveLength(1);
});

it("goes back to the usual language for the next files", async () => {
  const user = await renderApp();
  await drop("one.m4a");
  await waitFor(() => expect(imported()).toHaveLength(1));
  await user.click(button("Language and channels"));
  await user.click(screen.getByRole("switch", { name: "Keep channels separate" }));
  await waitFor(() => expect(calls()[1]).toMatchObject({ separateChannels: true }));
  await user.click(button("Remove one.m4a"));
  await waitFor(() => expect(useImports.getState().files).toHaveLength(0));
  await drop("two.wav");
  await waitFor(() => expect(calls()[2]).toMatchObject({ separateChannels: false, language: null }));
});

it("removes a file that waits, and leaves no meeting behind", async () => {
  const user = await renderApp();
  await drop("one.m4a", "two.wav");
  await waitFor(() => expect(imported()).toHaveLength(2));
  await user.click(button("Remove two.wav"));
  await waitFor(() => expect(rows()).toEqual(["one.m4aWaiting"]));
  expect(meetingOf("two.wav")).toBeUndefined();
  await setJob("one.m4a", { state: "preparing" });
  await waitFor(() => expect(screen.queryByRole("button", { name: "Remove one.m4a" })).toBeNull());
});

it("says why a file failed, first, and tries only that one again", async () => {
  const user = await renderApp();
  const invoke = backend.invoke.bind(backend);
  backend.invoke = async (command, args) => {
    if (command === "import_audio" && String(args.path).includes("two")) backend.failNext(command, CORRUPTED);
    return invoke(command, args);
  };
  await drop("one.m4a", "two.wav", "three.mp3");
  expect(await screen.findByRole("alert")).toHaveTextContent("The file can't be read.");
  await waitFor(() => expect(imported()).toHaveLength(3));
  expect(rows()[0]).toContain("two.wav");
  backend.invoke = invoke;
  await user.click(button("Try again"));
  await waitFor(() => expect(imported()).toEqual(["one.m4a", "two.wav", "three.mp3", "two.wav"]));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("can forget files that failed", async () => {
  const user = await renderApp();
  backend.failNext("import_audio", CORRUPTED);
  await drop("one.m4a");
  await waitFor(() => expect(heading()).toBe("1 file couldn't be added"));
  await user.click(button("Clear"));
  expect(screen.queryByRole("region", { name: "Files being added" })).toBeNull();
});

it("goes on while the person is on another screen, and takes more files", async () => {
  const user = await renderApp();
  const release = holdImports();
  await drop("one.m4a", "two.wav");
  expect(rows()).toEqual(["one.m4aAdding", "two.wavWaiting"]);
  await user.click(button("AI Models"));
  await release();
  await drop("three.mp3");
  // Nothing was being done there, so the files are shown.
  expect(useNav.getState().route).toEqual({ name: "meetings" });
  await release();
  await release();
  await waitFor(() => expect(imported()).toEqual(["one.m4a", "two.wav", "three.mp3"]));
  expect(heading()).toBe("Adding 3 files");
});

it("stays on an open meeting, with a way to the files", async () => {
  const user = await openTranscript();
  await drop("one.m4a");
  expect(useNav.getState().route.name).toBe("transcript");
  expect((await screen.findAllByText("Adding 1 file"))[0]).toBeVisible();
  await user.click(button("Show"));
  expect(useNav.getState().route).toEqual({ name: "meetings" });
  expect(rows()).toHaveLength(1);
});

it("stays on a recording", async () => {
  const user = await renderApp("recording");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await drop("one.m4a");
  expect(useNav.getState().route.name).toBe("recording");
  await waitFor(() => expect(imported()).toHaveLength(1));
});

it("adds files behind an open dialog without losing what is in it", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Organise" }));
  await user.type(screen.getByRole("textbox"), "Tidy up");
  await drop("one.m4a");
  expect(screen.getByRole("textbox")).toHaveValue("Tidy up");
  await waitFor(() => expect(imported()).toHaveLength(1));
  await user.keyboard("{Escape}");
  await waitFor(() => expect(rows()).toHaveLength(1));
});

it("offers no way out of a dialog elsewhere that would lose what is in it", async () => {
  const user = await openTranscript();
  await user.click(button("Edit Speakers"));
  await drop("one.m4a");
  expect(screen.getByRole("dialog", { name: "Edit speakers" })).toBeVisible();
  expect((await screen.findAllByText("Adding 1 file"))[0]).toBeVisible();
  expect(screen.queryByRole("button", { name: "Show", hidden: true })).toBeNull();
});

it("shows the files when there are no meetings yet", async () => {
  await renderApp("empty");
  const release = holdImports();
  await drop("one.m4a");
  expect(rows()).toEqual(["one.m4aAdding"]);
  expect(screen.queryByText("Record your first meeting")).toBeNull();
  await release();
});
