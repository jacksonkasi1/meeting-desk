import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { useNav } from "@/stores/nav";
import { useNotesStore } from "@/stores/notes";
import type { AppError } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { button, lines, page, TITLE, write } from "./notes-editor";
import { renderApp } from "./render-app";

const DISK: AppError = { code: "disk_full", message: "The disk is full.", action: null };

const saves = () => backend.called("save_notes_document");
const saved = (id = "m-review") => backend.state.notes.get(id);
const tab = (user: UserEvent, name: string) => user.click(screen.getByRole("tab", { name }));

const realInvoke = backend.invoke;
afterEach(() => {
  backend.invoke = realInvoke;
});

/** Holds a command until it is released. */
function hold(name: string) {
  const invoke = backend.invoke.bind(backend);
  const waiting: (() => void)[] = [];
  backend.invoke = async (command, args) => {
    if (command === name) await new Promise<void>((resolve) => waiting.push(resolve));
    return invoke(command, args);
  };
  return { waiting, release: () => act(async () => waiting.shift()?.()) };
}

async function open(scenario?: Scenario, title: string | RegExp = TITLE) {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: title }));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  await screen.findByRole("textbox", { name: "My thoughts" });
  return user;
}

it("is a blank page that saves by itself once typing stops", async () => {
  await open();
  expect(page().querySelector("[data-placeholder]")).toHaveAttribute("data-placeholder", "Write, or press / to add something");
  // It never takes the keyboard by itself.
  expect(page()).not.toHaveFocus();
  await write("Call Priya");
  expect(saves()).toHaveLength(0);
  await waitFor(() => expect(saved()).toEqual(lines("Call Priya")));
  expect(saves()).toHaveLength(1);
  // The answer to its own save changes nothing.
  expect(page()).toHaveTextContent("Call Priya");
  expect(page()).toHaveFocus();
});

it.each<[string, (user: UserEvent) => Promise<void> | void]>([
  ["another view", (user) => tab(user, "Transcript")],
  ["another screen", (user) => user.click(button("Settings"))],
  ["another window", () => void fireEvent.blur(window)],
  ["closing the page", () => void fireEvent(window, new Event("pagehide"))],
  ["pressing Command, before Q", (user) => user.keyboard("{Meta}")],
])("saves at once before %s", async (_, leave) => {
  const user = await open();
  await write("Do not lose this");
  await act(async () => leave(user));
  await waitFor(() => expect(saved()).toEqual(lines("Do not lose this")), { timeout: 300 });
});

it("keeps what is typed during a slow save, and saves it next", async () => {
  await open();
  const { waiting, release } = hold("save_notes_document");
  await write("One");
  await waitFor(() => expect(waiting).toHaveLength(1));
  await write(" two");
  await release();
  expect(page()).toHaveTextContent("One two");
  await waitFor(() => expect(waiting).toHaveLength(1));
  await release();
  expect(saved()).toEqual(lines("One two"));
});

it("does not let a change event replace what is being written", async () => {
  await open();
  await write("Mine");
  backend.state.notes.set("m-review", lines("Older"));
  await act(async () => bus.emit("notes-changed"));
  expect(page()).toHaveTextContent("Mine");
});

it("saves each meeting's notes to that meeting while switching between them", async () => {
  const user = await open();
  const { waiting, release } = hold("save_notes_document");
  await write("For the first");
  await user.click(button("Meetings"));
  await user.click(await screen.findByRole("button", { name: "Incident review" }));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  await screen.findByRole("textbox", { name: "My thoughts" });
  await write("For the second");
  await user.click(button("Meetings"));
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  // Not saved yet, and still there.
  expect(await screen.findByRole("textbox", { name: "My thoughts" })).toHaveTextContent("For the first");
  while (waiting.length > 0) await release();
  await waitFor(() => expect(saved()).toEqual(lines("For the first")));
  expect(saved("m-done")).toEqual(lines("For the second"));
});

it("says quietly that a save failed, keeps the text and tries again", async () => {
  await open();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  backend.failNext("save_notes_document", DISK);
  await write("Keep me");
  expect(await screen.findByText(/Not saved yet, trying again. The disk is full./)).toBeVisible();
  expect(page()).toHaveTextContent("Keep me");
  await act(() => vi.advanceTimersByTimeAsync(2500));
  expect(saved()).toEqual(lines("Keep me"));
  expect(screen.queryByText(/Not saved yet/)).toBeNull();
  vi.useRealTimers();
});

it("tries again after the notes are closed", async () => {
  const user = await open();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await write("Keep me");
  const invoke = backend.invoke.bind(backend);
  backend.invoke = async (command, args) => {
    if (command === "save_notes_document") throw DISK;
    return invoke(command, args);
  };
  await user.click(button("Settings"));
  await act(async () => undefined);
  expect(saved()).toBeUndefined();
  backend.invoke = invoke;
  await act(() => vi.advanceTimersByTimeAsync(6000));
  expect(saved()).toEqual(lines("Keep me"));
  // Nothing stays in memory once it is saved and closed.
  expect(useNotesStore.getState().drafts).toEqual({});
  vi.useRealTimers();
});

it("does not offer an empty page when the notes could not be read", async () => {
  const user = await renderApp("notes");
  await user.click(await screen.findByRole("button", { name: TITLE }));
  backend.failNext("get_notes_document", { code: "internal", message: "The notes can't be read.", action: null });
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The notes can't be read.");
  expect(screen.queryByRole("textbox")).toBeNull();
  await user.click(button("Try again"));
  expect(await screen.findByRole("textbox", { name: "My thoughts" })).toHaveTextContent(/^Ask Karthik/);
});

it("copies the notes as text", async () => {
  const user = await open("notes");
  const spy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  await user.click(within(screen.getByRole("group", { name: "Text tools" })).getByRole("button", { name: "Copy" }));
  expect(String(spy.mock.calls[0]?.[0])).toMatch(/^Ask Karthik[\s\S]*\n\n\[x\] Send[\s\S]*பேசலாம்\.\n\nTheir chart/);
  spy.mockRestore();
});

it("has notes before there is a transcript, and writing goes on when it arrives", async () => {
  await open("default", "Quarterly risk committee");
  await write("While it");
  const area = page();
  await act(async () => {
    const meeting = backend.state.meetings.find((m) => m.id === "m-processing");
    Object.assign(meeting ?? {}, { status: "ready", speakerCount: 2 });
    const written = structuredClone(backend.state.transcripts.get("m-review"));
    if (written && meeting) backend.state.transcripts.set(meeting.id, { ...written, meeting });
    bus.emit("meetings-changed");
  });
  await screen.findByRole("tab", { name: "Summary" });
  expect(page()).toBe(area);
  expect(area).toHaveFocus();
  await write(" works");
  expect(area).toHaveTextContent("While it works");
});

it("leads from a search to the notes that match", async () => {
  const user = await renderApp("notes");
  await user.type(await screen.findByRole("searchbox"), "slide 12");
  await screen.findByText(/Their chart from/);
  await user.click(await screen.findByRole("button", { name: TITLE }));
  expect(await screen.findByRole("tab", { name: "My thoughts" })).toHaveAttribute("aria-selected", "true");
});

it("writes beside a running recording, and finds the notes in the finished meeting", async () => {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  const pad = await screen.findByRole("textbox", { name: "My thoughts" });
  // It never takes the keyboard by itself.
  expect(pad).not.toHaveFocus();
  await write("Ask about the budget");
  expect(screen.getByRole("timer")).toBeVisible();
  expect(backend.called("pause_recording")).toHaveLength(0);
  await user.click(button("Stop Recording"));
  await waitFor(() => expect(useNav.getState().route.name).toBe("transcript"));
  await waitFor(() => expect(saved("m-live")).toEqual(lines("Ask about the budget")));
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  expect(await screen.findByRole("textbox", { name: "My thoughts" })).toHaveTextContent("Ask about the budget");
});

it("does not hold up stopping when saving the notes is slow", async () => {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  hold("save_notes_document");
  await user.click(await screen.findByRole("tab", { name: "My thoughts" }));
  await screen.findByRole("textbox", { name: "My thoughts" });
  await write("Slow");
  await user.click(button("Stop Recording"));
  await waitFor(() => expect(useNav.getState().route.name).toBe("transcript"));
});

it("keeps the notes out of the console and out of storage", async () => {
  const log = vi.spyOn(console, "log");
  await open("notes");
  expect(log).not.toHaveBeenCalled();
  expect(JSON.stringify({ ...localStorage, ...sessionStorage })).not.toContain("Karthik");
  expect(within(document.body).queryByText(/Not saved/)).toBeNull();
  log.mockRestore();
});
