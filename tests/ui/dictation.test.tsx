import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useRef, useState } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictateButton } from "@/features/dictation/dictate-button";
import { DictationWindow } from "@/features/dictation/dictation-window";
import { useBrief } from "@/stores/brief";
import { useToasts } from "@/stores/toasts";
import type { DictationStatus } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, editor, lines, openNotes, page, press, write } from "./notes-editor";

const NAME = "Dictate into my notes";
const FINISH = "Finish dictation";
const bar = () => screen.queryByRole("group", { name: "Dictation" });
const emit = (event: string, payload: unknown) => act(async () => bus.emit(event, payload));
const status = (next: DictationStatus) => emit("dictation-status", next);
const listening = (id: number) => status({ phase: "listening", id, held: false, waitingForModel: false });
afterEach(() => vi.restoreAllMocks());

/** Rust answers only as far as the test says. */
const quiet = () => {
  const invoke = backend.invoke.bind(backend);
  return vi.spyOn(backend, "invoke").mockImplementation(async (command, args) =>
    ["dictate_here", "dictation_cancel", "dictation_escape"].includes(command)
      ? void backend.calls.push({ command, args })
      : invoke(command, args),
  );
};

// First, because the cursor is remembered as long as the app is open.
it("goes to the end when there was never a cursor", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("First", "Second")));
  quiet();
  await userEvent.click(button(NAME));
  await listening(1);
  await emit("dictation-insert", "third.");
  await emit("dictation-insert", "Fourth.");
  expect(page()).toHaveTextContent("FirstSecond third. Fourth.");
});

it("writes what was said into an empty page, and saves it as typed text is", async () => {
  const user = await openNotes();
  await user.click(button(NAME));
  await screen.findByText(/revised budget/);
  const [finish] = screen.getAllByRole("button", { name: FINISH });
  if (finish) await user.click(finish);
  await waitFor(() => expect(page()).toHaveTextContent(/^I'll send the revised budget/));
  await waitFor(() => expect(JSON.stringify(backend.state.notes.get("m-review"))).toContain("revised budget"));
  await waitFor(() => expect(bar()).toBeNull());
  expect(backend.called("pause_recording")).toEqual([]);
});

it("inserts at the cursor with spaces, as one step that ⌘Z takes back", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("Ask today", "Second")));
  quiet();
  await act(async () => {
    page().focus();
    editor().commands.setTextSelection(4);
  });
  await userEvent.click(button(NAME));
  await listening(1);
  await emit("dictation-insert", "Priya and Karthik");
  expect(page()).toHaveTextContent("Ask Priya and Karthik todaySecond");
  await write("!");
  await act(async () => void editor().commands.undo());
  expect(page()).toHaveTextContent("Ask Priya and Karthik todaySecond");
  await act(async () => void editor().commands.undo());
  expect(page()).toHaveTextContent("Ask todaySecond");
});

it("keeps the lines and points of a style", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("Before")));
  quiet();
  await act(async () => {
    page().focus();
    editor().commands.focus("end");
  });
  await userEvent.click(button(NAME));
  await listening(1);
  await emit("dictation-insert", "Hello Ravi,\nTwo things:\n- the rent\n- the budget");
  expect(page()).toHaveTextContent(/Before\s?Hello Ravi,Two things:the rentthe budget/);
  expect(page().querySelectorAll("li")).toHaveLength(2);
  await act(async () => void editor().commands.undo());
  expect(page()).toHaveTextContent(/^Before$/);
});

it("inserts nothing after Esc, and offers what was said to be copied", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("Before")));
  quiet();
  await userEvent.click(button(NAME));
  await listening(1);
  await press("Escape");
  // Rust is told that it must not be typed, not that it is to be thrown away.
  expect(backend.called("dictation_escape")).toHaveLength(1);
  expect(backend.called("dictation_cancel")).toEqual([]);
  await status({ phase: "finishing", id: 1 });
  await status({ phase: "card", id: 1, text: "A long thought", copied: false, why: "escaped" });
  expect(bar()).toBeNull();
  expect(page()).toHaveTextContent(/^Before$/);
  const [toast] = useToasts.getState().toasts;
  expect(toast?.message).toBe("You pressed Esc, so nothing was typed.");
  expect(toast?.button?.label).toBe("Copy");
});

it("throws a dictation away with the button", async () => {
  await openNotes();
  quiet();
  await userEvent.click(button(NAME));
  await listening(1);
  await userEvent.click(button("Cancel dictation"));
  expect(bar()).toBeNull();
  expect(backend.called("dictation_cancel")).toHaveLength(1);
  expect(backend.called("dictation_escape")).toEqual([]);
  await listening(1);
  expect(bar()).toBeNull();
});

it("cancels when the page is closed meanwhile", async () => {
  const user = await openNotes();
  quiet();
  await user.click(button(NAME));
  await listening(1);
  await user.click(screen.getByRole("tab", { name: "Transcript" }));
  await waitFor(() => expect(backend.called("dictation_cancel")).toHaveLength(1));
});

it("shows the bar of the page when the shortcut started it", async () => {
  await openNotes();
  await act(async () => page().focus());
  await status({ phase: "starting", id: 5 });
  expect(bar()).toBeVisible();
  await emit("dictation-insert", "From the shortcut");
  expect(page()).toHaveTextContent("From the shortcut");
  await status({ phase: "done", id: 5 });
  await status({ phase: "idle" });
  expect(bar()).toBeNull();
});

it("says what is wrong, and leads out of it", async () => {
  const user = await openNotes();
  quiet();
  await user.click(button(NAME));
  await status({ phase: "failed", id: 2, error: { code: "model_missing", message: "Add a speech model to dictate.", action: null }, help: "choose_model", again: true });
  expect(bar()).toBeNull();
  expect(await screen.findByText("Add a speech model to dictate.")).toBeVisible();
  await user.click(button("Choose a Model"));
  expect(backend.called("dictation_help")).toEqual([{ help: "choose_model" }]);
});

function Fields() {
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("What about");
  return (
    <TooltipProvider>
      <div className="relative">
        <textarea ref={field} aria-label="Question" value={text} onChange={(event) => setText(event.target.value)} />
        <DictateButton field={field} label="Dictate your question" />
      </div>
      <input aria-label="Search" type="search" />
      <input aria-label="Password" type="password" />
      <DictationWindow />
    </TooltipProvider>
  );
}

it("writes into a plain field with a microphone", async () => {
  render(<Fields />);
  quiet();
  await userEvent.click(button("Dictate your question"));
  await listening(1);
  await emit("dictation-insert", "the budget?");
  expect(screen.getByLabelText("Question")).toHaveValue("What about the budget?");
});

it("writes into a field without one, and shows a bar for it", async () => {
  render(<Fields />);
  await act(async () => screen.getByLabelText("Search").focus());
  await listening(8);
  expect(bar()).toBeVisible();
  await emit("dictation-insert", "budget");
  expect(screen.getByLabelText("Search")).toHaveValue("budget");
});

it("tells Rust only when it changes whether a text has the cursor", async () => {
  render(<Fields />);
  const focus = (name: string) => act(async () => screen.getByLabelText(name).focus());
  await focus("Question");
  await focus("Search");
  await focus("Password");
  await focus("Question");
  expect(backend.called("dictation_field")).toEqual([{ has: true }, { has: false }, { has: true }]);
});

it("says that the words were copied when the field is gone", async () => {
  render(<Fields />);
  await status({ phase: "card", id: 3, text: "Words", copied: true, why: "no_text_field" });
  expect(useBrief.getState().brief?.message).toBe("Copied");
  expect(useToasts.getState().toasts).toEqual([]);
});

/** The clock is only stopped once the page is there. */
const wait = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));
afterEach(() => vi.useRealTimers());

it("offers a word that is corrected in the notes right after it was dictated", async () => {
  await openNotes("default", () => backend.state.notes.set("m-review", lines("Before")));
  await act(async () => {
    page().focus();
    editor().commands.focus("end");
  });
  vi.useFakeTimers();
  await emit("dictation-insert", "Then ask Kartikk.");
  await wait(3000);
  expect(backend.called("dictation_corrected")).toEqual([]);
  const at = editor().state.doc.textContent.indexOf("Kartikk") + 1;
  await act(async () => void editor().commands.insertContentAt({ from: at, to: at + 7 }, "Karthik"));
  await act(async () => void editor().commands.insertContentAt(editor().state.doc.content.size - 1, " And more"));
  await wait(1000);
  expect(backend.called("dictation_corrected")).toEqual([]);
  // A second and a half after the last key, with no Return.
  await wait(750);
  expect(backend.called("dictation_corrected")).toEqual([
    { before: "Then ask Kartikk.", after: "Then ask Karthik. And more" },
  ]);
});

it("offers a word that is corrected in a plain field, also when it is sent at once", async () => {
  render(<TooltipProvider><DictationWindow /><input aria-label="Ask" /></TooltipProvider>);
  const field = screen.getByLabelText<HTMLInputElement>("Ask");
  field.focus();
  vi.useFakeTimers();
  await emit("dictation-insert", "Ask Kartikk");
  field.value = "Ask Karthik";
  await wait(300);
  field.value = "";
  await wait(3000);
  expect(backend.called("dictation_corrected")).toEqual([{ before: "Ask Kartikk", after: "Ask Karthik" }]);
});

it("notices the next corrected word too, and nothing after sending", async () => {
  render(<TooltipProvider><DictationWindow /><input aria-label="Ask" /></TooltipProvider>);
  const field = screen.getByLabelText<HTMLInputElement>("Ask");
  field.focus();
  vi.useFakeTimers();
  await emit("dictation-insert", "Ask Kartikk on Monday");
  for (const text of ["Ask Karthik on Monday", "Ask Karthik on Tuesday", "", "Ask Asha on Friday"]) {
    field.value = text;
    await wait(3000);
  }
  expect(backend.called("dictation_corrected")).toEqual([
    { before: "Ask Kartikk on Monday", after: "Ask Karthik on Monday" },
    // Always from what was dictated, so Rust sees every word that is another now.
    { before: "Ask Kartikk on Monday", after: "Ask Karthik on Tuesday" },
  ]);
});
