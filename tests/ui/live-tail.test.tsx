import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { STEP } from "@/hooks/use-steps";
import { go } from "@/stores/nav";
import type { LiveLine } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, renderApp } from "./render-app";

const MANY = 3000;
/** Each a paragraph of its own, as nobody is known to have said it. */
const line = (id: number): LiveLine => ({ id, startMs: id * 1000, text: `Words ${id}`, settled: true, speaker: null });
const hear = (...ids: number[]) =>
  act(() => bus.emit("live-transcript", { meetingId: "m-live", state: "on", message: null, lines: ids.map(line) }));

/** jsdom has no layout: the test says when the first words drawn come near. */
let watching: (() => void)[] = [];
class StartWatcher {
  private near: () => void;
  constructor(changed: (entries: { isIntersecting: boolean }[]) => void) {
    this.near = () => changed([{ isIntersecting: true }]);
  }
  observe() {
    watching.push(this.near);
  }
  disconnect() {
    watching = watching.filter((near) => near !== this.near);
  }
}
const scrollNearTheStart = () => act(() => watching.forEach((near) => near()));

// Not `unstubAllGlobals`: that would also take away what the setup of all tests stubs.
beforeEach(() => vi.stubGlobal("IntersectionObserver", StartWatcher));
afterEach(() => {
  watching = [];
  Reflect.deleteProperty(globalThis, "IntersectionObserver");
});

const ROW = 50;

/** A recording of hours, opened at its end. Every paragraph is as high as `ROW`. */
async function openLong() {
  const user = await renderApp("live", () => {
    if (backend.state.live) backend.state.live.lines = Array.from({ length: MANY }, (_, id) => line(id));
    // Only the test speaks: the mock adds a word whenever its clock is at a full step, which it now never is.
    if (backend.state.recording) backend.state.recording.elapsedMs += 1;
  });
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  const feed = await screen.findByRole("log");
  // Asked for often, so not by role, which jsdom works out slowly.
  const drawn = () => [...feed.querySelectorAll('ul[aria-label="Spoken so far"] > li')];
  await waitFor(() => expect(drawn().length).toBeGreaterThan(0));
  // The style sheet is not loaded here, and it says that this is what scrolls.
  feed.style.overflowY = "auto";
  Object.defineProperty(feed, "scrollHeight", { configurable: true, get: () => drawn().length * ROW });
  const readFurtherUp = (top: number) => {
    feed.scrollTop = top;
    fireEvent.scroll(feed);
  };
  return { user, feed, drawn, readFurtherUp };
}

it("draws the newest words of a long recording, and goes on following them", async () => {
  const { feed, drawn } = await openLong();
  expect(drawn()).toHaveLength(STEP);
  expect(within(feed).getByText(`Words ${MANY - 1}`)).toBeInTheDocument();
  expect(within(feed).queryByText("Words 0")).toBeNull();
  hear(MANY);
  expect(within(feed).getByText(`Words ${MANY}`)).toBeInTheDocument();
  expect(feed.scrollTop).toBe(feed.scrollHeight);
  // Hours later it is still no more than fits a few screens.
  for (let id = MANY + 1; id < MANY + 300; id += 1) hear(id);
  expect(drawn().length).toBeLessThanOrEqual(2 * STEP);
  expect(feed.scrollTop).toBe(feed.scrollHeight);
});

it("leaves the words where they are for somebody who reads further up while more arrive", async () => {
  const { feed, drawn, readFurtherUp } = await openLong();
  readFurtherUp(500);
  const first = drawn()[0]?.textContent;
  hear(...Array.from({ length: 200 }, (_, i) => MANY + i));
  // Nothing is taken away above what is being read, and nothing moves.
  expect(drawn()[0]?.textContent).toBe(first);
  expect(drawn()).toHaveLength(STEP + 200);
  expect(feed.scrollTop).toBe(500);
});

it("adds earlier words for somebody who scrolls up, without moving what is read", async () => {
  const { user, feed, drawn, readFurtherUp } = await openLong();
  // Following the end, the earlier ones are not asked for.
  expect(watching).toHaveLength(0);
  readFurtherUp(500);
  scrollNearTheStart();
  expect(drawn()).toHaveLength(2 * STEP);
  expect(within(feed).getByText(`Words ${MANY - 2 * STEP}`)).toBeInTheDocument();
  // As much lower as the earlier words are high.
  expect(feed.scrollTop).toBe(500 + STEP * ROW);
  scrollNearTheStart();
  expect(drawn()).toHaveLength(3 * STEP);
  expect(feed.scrollTop).toBe(500 + 2 * STEP * ROW);

  // Back at the newest, the start goes again.
  await user.click(button("Go to the latest"));
  expect(drawn()).toHaveLength(STEP);
  hear(MANY);
  expect(drawn()).toHaveLength(STEP + 1);
  expect(feed.scrollTop).toBe(feed.scrollHeight);
});

it("draws the words a source leads to, however early they were said", async () => {
  const { feed } = await openLong();
  expect(within(feed).queryByText("Words 40")).toBeNull();
  act(() => go({ name: "recording", startMs: 40_000 }));
  expect(await within(feed).findByText("Words 40")).toBeInTheDocument();
  expect(within(feed).getByText(`Words ${MANY - 1}`)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Go to the latest" })).toBeInTheDocument();
});
