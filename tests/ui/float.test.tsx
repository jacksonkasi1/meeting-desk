import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import axe from "axe-core";
import { afterEach, expect, it, vi } from "vitest";
import { Float } from "@/features/float/float";
import type { DictationStatus, FloatStatus, NotTyped } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { makeFloatStatus } from "./mock/commands-floating";

const emit = (event: string, payload: unknown) => act(async () => bus.emit(event, payload));
const show = (status: Partial<FloatStatus>) => emit("float-status", { ...makeFloatStatus(), ...status });
const open = async (status: Partial<FloatStatus> = {}) => {
  render(<Float />);
  await screen.findByRole("img", { name: "Meeting Desk" });
  await show(status);
};
const button = (name: string) => screen.getByRole("button", { name });
const point = async (element: Element) => {
  document.elementFromPoint = () => element;
  await emit("float-pointer", { x: 1, y: 1 });
};
const card = (next: Partial<Extract<DictationStatus, { phase: "card" }>>): Partial<FloatStatus> => ({
  form: "card",
  dictation: { phase: "card", id: 1, text: "My words", copied: true, why: null, ...next },
});
const live = (dictation: DictationStatus): Partial<FloatStatus> => ({ form: "live", dictation });
const LISTENING: DictationStatus = { phase: "listening", id: 1, held: false, waitingForModel: false };

afterEach(() => {
  vi.restoreAllMocks();
  document.elementFromPoint = () => null;
});

it("rests as a pill and says when a meeting is recorded", async () => {
  await open({ recording: { phase: "recording", elapsedS: 3 } });
  expect(screen.getByRole("img", { name: "Meeting Desk, recording a meeting" })).toBeInTheDocument();
});

it("names the button that is pointed at, with a shortcut only if one works", async () => {
  await open({
    form: "open",
    shortcuts: [
      { action: "dictate", label: "⌥D", problem: "needs_accessibility" },
      { action: "quick_notes", label: null, problem: "taken" },
    ],
  });
  await point(button("Dictate"));
  expect(screen.getByText("Dictate")).toHaveTextContent("Dictate⌥D");
  await point(button("Quick Notes"));
  expect(screen.getByText("Quick Notes").textContent).toBe("Quick Notes");
  await emit("float-pointer", null);
  expect(screen.queryByText("Quick Notes")).toBeNull();
});

it("presses, and opens the menus", async () => {
  await open({ form: "open" });
  fireEvent.click(button("Quick Notes"));
  fireEvent.click(button("Notetaker options"));
  fireEvent.contextMenu(button("Start Notetaker"));
  fireEvent.contextMenu(button("Dictate"));
  expect(backend.called("float_press")).toEqual([{ action: "quick_notes" }]);
  expect(backend.called("float_menu")).toEqual([{ action: "notetaker" }, { action: "notetaker" }, { action: null }]);
});

it("is dragged after 4 px, and then does not count as pressed", async () => {
  await open({ form: "open" });
  const dictate = button("Dictate");
  const move = (x: number) => fireEvent(window, new MouseEvent("pointermove", { screenX: x }));
  const down = () => fireEvent(dictate, new MouseEvent("pointerdown", { bubbles: true, screenX: 0 }));
  down();
  move(3);
  expect(backend.called("float_drag")).toHaveLength(0);
  move(5);
  move(9);
  expect(backend.called("float_drag")).toHaveLength(1);
  fireEvent.click(dictate);
  expect(backend.called("float_press")).toEqual([]);
  down();
  fireEvent.click(dictate);
  expect(backend.called("float_press")).toEqual([{ action: "dictate" }]);
});

it("shows words that may change fainter, and forgets them with the next dictation", async () => {
  await open(live(LISTENING));
  await emit("dictation-words", { id: 1, settled: "Send it", partial: "on Friday" });
  expect(screen.getByText("on Friday")).toHaveClass("opacity-60");
  expect(screen.getByText(/Send it/)).not.toHaveClass("opacity-60");
  await show(live({ ...LISTENING, id: 2 }));
  expect(screen.queryByText(/Send it/)).toBeNull();
});

it("finishes and cancels", async () => {
  await open(live(LISTENING));
  fireEvent.click(button("Finish dictation"));
  fireEvent.click(button("Cancel dictation"));
  expect(backend.called("float_press")).toEqual([{ action: "dictate" }]);
  expect(backend.called("dictation_cancel")).toHaveLength(1);
});

it("offers Undo only when it can", async () => {
  await open(live({ phase: "done", id: 1, canUndo: true }));
  fireEvent.click(button("Undo"));
  expect(backend.called("dictation_undo")).toHaveLength(1);
  await show(live({ phase: "done", id: 1, canUndo: false }));
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  expect(button("Copy")).toBeInTheDocument();
});

it.each<[NotTyped, RegExp, string | null]>([
  ["no_permission", /Press ⌘V/, "Type It for Me"],
  ["update_took_permission", /was updated/, "Type It for Me"],
  ["moved_away", /another window/, "Paste"],
  ["password_field", /password field/, "Paste"],
  ["no_text_field", /not in a text/, "Paste"],
  ["interrupted", /came to the front/, "Paste"],
  ["locked", /was locked/, "Paste"],
  ["also_in_meeting", /also in the meeting/, null],
])("explains a card: %s", async (why, text, main) => {
  await open(card({ why, copied: why !== "password_field" }));
  expect(screen.getByRole("status")).toHaveTextContent(why === "password_field" ? "Not typed" : "Copied");
  expect(screen.getByText("My words")).toBeInTheDocument();
  expect(screen.getByText(text)).toBeInTheDocument();
  expect(screen.getAllByRole("button").map((b) => b.textContent).filter(Boolean)).toEqual(["Copy", main].filter(Boolean));
  const { violations } = await axe.run(document.body, { rules: { "color-contrast": { enabled: false }, region: { enabled: false } } });
  expect(violations.map((v) => v.id)).toEqual([]);
});

it("shows a failure with one button", async () => {
  await open({
    form: "card",
    dictation: { phase: "failed", id: 1, error: { code: "internal", message: "Meeting Desk may not use the microphone.", action: null }, help: "allow_microphone" },
  });
  fireEvent.click(button("Open Settings"));
  expect(backend.called("dictation_help")).toEqual([{ help: "allow_microphone" }]);
  fireEvent.click(button("Close"));
  expect(backend.called("dictation_dismiss")).toHaveLength(1);
});

it("tells Rust that it has shrunk, after it has", async () => {
  await open({ form: "open" });
  await show({ form: "rest" });
  expect(button("Dictate")).toBeInTheDocument();
  expect(backend.called("float_settled")).toEqual([]);
  await waitFor(() => expect(backend.called("float_settled")).toEqual([{ form: "rest" }]));
  expect(screen.getByRole("img", { name: "Meeting Desk" })).toBeInTheDocument();
});

it("reports a taller window before it grows, and a lower one after", async () => {
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
    return this.classList.contains("dictation-row") ? 40 : this.querySelector(".dictation-scroll") && !this.dataset.size ? 60 : 0;
  });
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(0);
  await open(live(LISTENING));
  await emit("dictation-words", { id: 1, settled: "Send it", partial: "" });
  const heights = () => backend.called("float_height").map(({ height }) => height as number);
  const [low, high] = heights();
  expect(high).toBeGreaterThan(low ?? 0);
  await show(live({ phase: "done", id: 1, canUndo: true }));
  expect(heights()).toHaveLength(2);
  await waitFor(() => expect(heights()).toEqual([low, high, low]));
});
