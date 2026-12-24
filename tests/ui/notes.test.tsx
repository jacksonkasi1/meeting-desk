import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { useNav } from "@/stores/nav";
import { useNotesStore } from "@/stores/notes";
import type { AppError } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const TITLE = "Vendor onboarding review";
const DISK: AppError = { code: "disk_full", message: "The disk is full.", action: null };

const field = (name = "My notes") => screen.getByRole("textbox", { name });
const saves = () => backend.called("save_notes");
const saved = (id = "m-review") => backend.state.notes.get(id);
const text = (value: string) => [{ kind: "text", text: value }];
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
  await user.click(await screen.findByRole("tab", { name: "My notes" }));
  await screen.findByRole("textbox", { name: "My notes" });
  return user;
}

const png = (size = 8, type = "image/png", name = "image.png") =>
  new File([new Uint8Array(size)], name, { type });
const paste = (target: HTMLElement, files: File[], data: Record<string, string> = {}) =>
  act(async () => {
    fireEvent.paste(target, {
      clipboardData: { files, getData: (type: string) => data[type] ?? "" },
    });
  });

it("is a blank page that saves by itself once typing stops", async () => {
  const user = await open();
  expect(screen.getByPlaceholderText("Write, or paste a link or a picture")).toBeVisible();
  await user.type(field(), "Call Priya");
  expect(saves()).toHaveLength(0);
  await waitFor(() => expect(saved()).toEqual(text("Call Priya")));
  expect(saves()).toHaveLength(1);
  // The answer to its own save changes nothing.
  expect(field()).toHaveValue("Call Priya");
  expect(field()).toHaveFocus();
});

it.each<[string, (user: UserEvent) => Promise<void> | void]>([
  ["another view", (user) => tab(user, "Transcript")],
  ["another screen", (user) => user.click(button("Settings"))],
  ["another window", () => void fireEvent.blur(window)],
  ["closing the page", () => void fireEvent(window, new Event("pagehide"))],
  ["pressing Command, before Q", (user) => user.keyboard("{Meta}")],
])("saves at once before %s", async (_, leave) => {
  const user = await open();
  await user.type(field(), "Do not lose this");
  await act(async () => leave(user));
  await waitFor(() => expect(saved()).toEqual(text("Do not lose this")), { timeout: 300 });
});

it("keeps what is typed during a slow save, and saves it next", async () => {
  const user = await open();
  const { waiting, release } = hold("save_notes");
  await user.type(field(), "One");
  await waitFor(() => expect(waiting).toHaveLength(1));
  await user.type(field(), " two");
  await release();
  expect(field()).toHaveValue("One two");
  await waitFor(() => expect(waiting).toHaveLength(1));
  await release();
  expect(saved()).toEqual(text("One two"));
});

it("does not let a change event replace what is being written", async () => {
  const user = await open();
  await user.type(field(), "Mine");
  backend.state.notes.set("m-review", [{ kind: "text", text: "Older" }]);
  await act(async () => bus.emit("notes-changed"));
  expect(field()).toHaveValue("Mine");
});

it("saves each meeting's notes to that meeting while switching between them", async () => {
  const user = await open();
  const { waiting, release } = hold("save_notes");
  await user.type(field(), "For the first");
  await user.click(button("Meetings"));
  await user.click(await screen.findByRole("button", { name: "Incident review" }));
  await user.click(await screen.findByRole("tab", { name: "My notes" }));
  await user.type(await screen.findByRole("textbox", { name: "My notes" }), "For the second");
  await user.click(button("Meetings"));
  await user.click(await screen.findByRole("button", { name: TITLE }));
  await user.click(await screen.findByRole("tab", { name: "My notes" }));
  // Not saved yet, and still there.
  expect(await screen.findByRole("textbox", { name: "My notes" })).toHaveValue("For the first");
  while (waiting.length > 0) await release();
  await waitFor(() => expect(saved()).toEqual(text("For the first")));
  expect(saved("m-done")).toEqual(text("For the second"));
});

it("says quietly that a save failed, keeps the text and tries again", async () => {
  const user = await open();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  backend.failNext("save_notes", DISK);
  await user.type(field(), "Keep me");
  expect(await screen.findByText(/Not saved yet, trying again. The disk is full./)).toBeVisible();
  expect(field()).toHaveValue("Keep me");
  await act(() => vi.advanceTimersByTimeAsync(2500));
  expect(saved()).toEqual(text("Keep me"));
  expect(screen.queryByText(/Not saved yet/)).toBeNull();
  vi.useRealTimers();
});

it("tries again after the notes are closed", async () => {
  const user = await open();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await user.type(field(), "Keep me");
  backend.failNext("save_notes", DISK);
  await user.click(button("Settings"));
  await waitFor(() => expect(saves()).toHaveLength(1));
  expect(saved()).toBeUndefined();
  await act(() => vi.advanceTimersByTimeAsync(2500));
  expect(saved()).toEqual(text("Keep me"));
  // Nothing stays in memory once it is saved and closed.
  expect(useNotesStore.getState().drafts).toEqual({});
  vi.useRealTimers();
});

it("does not offer an empty page when the notes could not be read", async () => {
  const user = await renderApp("notes");
  await user.click(await screen.findByRole("button", { name: TITLE }));
  backend.failNext("get_notes", { code: "internal", message: "The notes can't be read.", action: null });
  await user.click(await screen.findByRole("tab", { name: "My notes" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The notes can't be read.");
  expect(screen.queryByRole("textbox")).toBeNull();
  await user.click(button("Try again"));
  expect(await screen.findByRole("textbox", { name: "My notes" })).toHaveTextContent(/^Ask Karthik/);
});

it("pastes text plainly, whatever its format", async () => {
  const user = await open();
  await user.click(field());
  await paste(field(), [], { "text/plain": "Bold words", "text/html": "<b>Bold words</b>" });
  // The page does not touch it, so the field takes its plain text.
  expect(field()).toHaveValue("");
  await user.paste("Bold words");
  expect(field()).toHaveValue("Bold words");
  await user.type(field(), "<img src=x>");
  expect(document.querySelector("main b, main img")).toBeNull();
});

it("puts a pasted picture where the cursor is, and removes it again", async () => {
  const user = await open();
  await user.type(field(), "Before{Enter}After");
  (field() as HTMLTextAreaElement).setSelectionRange(7, 7);
  await paste(field(), [png()]);
  expect(await screen.findByRole("button", { name: "Show picture 1 larger" })).toBeVisible();
  expect(field()).toHaveValue("Before");
  const after = field("My notes after picture 1");
  expect(after).toHaveValue("After");
  expect(after).toHaveFocus();
  await waitFor(() => expect(saved()?.map((b) => b.kind)).toEqual(["text", "picture", "text"]));
  // Without the "data:" in front.
  expect(backend.called("add_note_picture")[0]?.data).toBe("AAAAAAAAAAA=");

  await user.click(button("Show picture 1 larger"));
  expect(await screen.findByRole("img", { name: "Picture 1" })).toBeVisible();
  await user.keyboard("{Escape}");
  await user.click(button("Remove picture 1"));
  expect(field()).toHaveValue("Before\nAfter");
  await waitFor(() => expect(saved()).toEqual(text("Before\nAfter")));
  // Undo brings it back, and once more takes it away.
  await user.keyboard("{Meta>}z{/Meta}");
  expect(screen.getByRole("button", { name: "Show picture 1 larger" })).toBeVisible();
});

it("goes on writing while a picture is being added", async () => {
  const user = await open();
  const { waiting, release } = hold("add_note_picture");
  await paste(field(), [png()]);
  expect(screen.getByText("Adding picture…")).toBeVisible();
  await user.type(field("My notes after picture 1"), "Meanwhile");
  await user.click(button("Settings"));
  await waitFor(() => expect(waiting).toHaveLength(1));
  await release();
  await waitFor(() => expect(saved()?.map((b) => b.kind)).toEqual(["picture", "text"]));
});

it.each<[string, File, string]>([
  ["too large", png(10 * 1024 * 1024 + 1), "This picture is too large."],
  ["of another kind", png(8, "image/heic"), "This kind of picture can't be added."],
])("explains a picture that is %s, and leaves the text as it was", async (_, file, message) => {
  const user = await open();
  await user.type(field(), "Words");
  await paste(field(), [file]);
  expect((await screen.findAllByText(message))[0]).toBeVisible();
  expect(screen.queryByText("Adding picture…")).toBeNull();
  expect(field()).toHaveValue("Words");
  expect(backend.called("add_note_picture")).toHaveLength(0);
});

it("takes the text when an app copied it as a picture too", async () => {
  await open();
  await paste(field(), [png()], { "text/plain": "A1 B1" });
  expect(backend.called("add_note_picture")).toHaveLength(0);
  await paste(field(), [png(8, "image/png", "shot.png")], { "text/plain": "shot.png" });
  await waitFor(() => expect(backend.called("add_note_picture")).toHaveLength(1));
});

it("shows in place that a picture is damaged", async () => {
  const user = await open("notes");
  const picture = await screen.findByRole("button", { name: "Show picture 1 larger" });
  await waitFor(() => expect(picture.querySelector("img")).not.toBeNull());
  fireEvent.error(picture.querySelector("img") as HTMLElement);
  expect(screen.getByText("This picture can't be shown.")).toBeVisible();
  await user.click(button("Remove picture 1"));
  expect(screen.queryByText("This picture can't be shown.")).toBeNull();
});

it("opens web links through the app, and nothing else", async () => {
  const user = await open();
  await user.type(field(), "https://a.example/x. javascript:alert(1) file:///etc/passwd");
  const links = screen.getAllByRole("link");
  expect(links.map((l) => l.textContent)).toEqual(["https://a.example/x"]);
  expect(links[0]).not.toHaveAttribute("href");
  await user.click(links[0] as HTMLElement);
  expect(backend.called("open_link")).toEqual([{ url: "https://a.example/x" }]);
  act(() => links[0]?.focus());
  await user.keyboard("{Enter}");
  expect(backend.called("open_link")).toHaveLength(2);
  backend.failNext("open_link", { code: "invalid_input", message: "This address can't be opened.", action: null });
  await user.click(links[0] as HTMLElement);
  expect((await screen.findAllByText("This address can't be opened."))[0]).toBeVisible();
});

it("undoes and repeats typing in steps, not letter by letter", async () => {
  const user = await open();
  await user.type(field(), "First");
  const now = Date.now();
  const clock = vi.spyOn(Date, "now").mockReturnValue(now + 5000);
  await user.type(field(), " second");
  await user.keyboard("{Meta>}z{/Meta}");
  expect(field()).toHaveValue("First");
  await user.keyboard("{Meta>}{Shift>}z{/Shift}{/Meta}");
  expect(field()).toHaveValue("First second");
  await user.keyboard("{Meta>}zz{/Meta}");
  expect(field()).toHaveValue("");
  clock.mockRestore();
  expect(backend.called("undo_edit")).toHaveLength(0);
});

it("continues a list, and ends it on an empty line", async () => {
  const user = await open();
  await user.type(field(), "- one{Enter}two{Enter}");
  expect(field()).toHaveValue("- one\n- two\n- ");
  await user.keyboard("{Enter}done");
  expect(field()).toHaveValue("- one\n- two\ndone");
});

it("moves past a picture with the arrow keys, and deletes it with Backspace", async () => {
  const user = await open("notes");
  const after = field("My notes after picture 1") as HTMLTextAreaElement;
  act(() => after.focus());
  after.setSelectionRange(0, 0);
  await user.keyboard("{ArrowUp}");
  expect(field()).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(after).toHaveFocus();
  await user.keyboard("{Backspace}");
  expect(screen.queryByRole("button", { name: /Show picture/ })).toBeNull();
  expect(field()).toHaveFocus();
});

it("copies the notes as text", async () => {
  const user = await open("notes");
  const spy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  await user.click(button("Copy notes"));
  expect(String(spy.mock.calls[0]?.[0])).toMatch(/^Ask Karthik[\s\S]*பேசலாம்\.\n\nTheir chart/);
  spy.mockRestore();
});

it("has notes before there is a transcript, and writing goes on when it arrives", async () => {
  const user = await open("default", "Quarterly risk committee");
  await user.type(field(), "While it");
  const area = field();
  await act(async () => {
    const meeting = backend.state.meetings.find((m) => m.id === "m-processing");
    Object.assign(meeting ?? {}, { status: "ready", speakerCount: 2 });
    const written = structuredClone(backend.state.transcripts.get("m-review"));
    if (written && meeting) backend.state.transcripts.set(meeting.id, { ...written, meeting });
    bus.emit("meetings-changed");
  });
  await screen.findByRole("tab", { name: "Summary" });
  expect(field()).toBe(area);
  expect(area).toHaveFocus();
  await user.keyboard(" works");
  expect(area).toHaveValue("While it works");
});

it("leads from a search to the notes that match", async () => {
  const user = await renderApp("notes");
  await user.type(await screen.findByRole("searchbox"), "slide 12");
  await screen.findByText(/Their chart from/);
  await user.click(await screen.findByRole("button", { name: TITLE }));
  expect(await screen.findByRole("tab", { name: "My notes" })).toHaveAttribute("aria-selected", "true");
});

it("writes beside a running recording, and finds the notes in the finished meeting", async () => {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  const pad = await screen.findByRole("textbox", { name: "My notes" });
  // It never takes the keyboard by itself.
  expect(pad).not.toHaveFocus();
  await user.type(pad, "Ask about the budget");
  expect(screen.getByRole("timer")).toBeVisible();
  expect(backend.called("pause_recording")).toHaveLength(0);
  await user.click(button("Stop Recording"));
  await waitFor(() => expect(useNav.getState().route.name).toBe("transcript"));
  await waitFor(() => expect(saved("m-live")).toEqual(text("Ask about the budget")));
  await user.click(await screen.findByRole("tab", { name: "My notes" }));
  expect(await screen.findByRole("textbox", { name: "My notes" })).toHaveValue("Ask about the budget");
});

it("does not hold up stopping when saving the notes is slow", async () => {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  hold("save_notes");
  await user.type(await screen.findByRole("textbox", { name: "My notes" }), "Slow");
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
