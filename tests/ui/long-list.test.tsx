import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { NoteList } from "@/features/quick-notes/note-list";
import { STEP } from "@/hooks/use-steps";
import { go } from "@/stores/nav";
import { backend } from "./mock/backend";
import { renderApp } from "./render-app";

const MANY = 500;

/** jsdom has no layout: the test says when the end of the list comes near. */
let watching: (() => void)[] = [];
class EndWatcher {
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
const scrollNearTheEnd = () => act(() => watching.forEach((near) => near()));

// Not `unstubAllGlobals`: that would also take away what the setup of all tests stubs.
beforeEach(() => vi.stubGlobal("IntersectionObserver", EndWatcher));
afterEach(() => {
  watching = [];
  Reflect.deleteProperty(globalThis, "IntersectionObserver");
});

function addMeetings(): void {
  const like = backend.state.meetings.find((m) => m.id === "m-ready");
  if (!like) throw new Error("The sample meeting is gone");
  for (let i = 0; i < MANY; i += 1) {
    const createdAtMs = like.createdAtMs - (i + 100) * 3_600_000;
    backend.state.meetings.push({ ...like, id: `m-many-${i}`, title: `Planning round ${i}`, createdAtMs });
  }
}

const rows = () => document.querySelectorAll("[data-meeting]");

it("draws a long list of meetings in steps, as its end comes near", async () => {
  await renderApp("default", addMeetings);
  await screen.findByRole("button", { name: "Vendor onboarding review" });
  const all = backend.state.meetings.length;
  expect(rows()).toHaveLength(STEP);
  scrollNearTheEnd();
  expect(rows()).toHaveLength(2 * STEP);
  // A day that was cut in two is still one group.
  const days = within(screen.getByRole("main")).getAllByRole("region").map((r) => r.getAttribute("aria-label"));
  expect(new Set(days).size).toBe(days.length);
  for (let step = 2; step * STEP < all; step += 1) scrollNearTheEnd();
  expect(rows()).toHaveLength(all);
  // Nothing is left to wait for.
  expect(watching).toHaveLength(0);
});

it("selects and reaches meetings that are not drawn yet", async () => {
  const user = await renderApp("default", addMeetings);
  const first = await screen.findByRole("button", { name: "Vendor onboarding review" });
  const all = backend.state.meetings.length;
  await user.keyboard("{Meta>}a{/Meta}");
  expect(within(screen.getByRole("toolbar", { name: "Selected meetings" })).getByRole("status")).toHaveTextContent(
    `${all} selected`,
  );
  await user.keyboard("{Escape}");
  act(() => first.focus());
  await user.keyboard("{End}");
  expect(rows()).toHaveLength(all);
  const oldest = backend.state.meetings.reduce((a, b) => (a.createdAtMs < b.createdAtMs ? a : b));
  expect(screen.getByRole("button", { name: oldest.title })).toHaveFocus();
});

it("comes back to the row of a meeting far down the list", async () => {
  await renderApp("default", addMeetings);
  await screen.findByRole("button", { name: "Vendor onboarding review" });
  act(() => go({ name: "transcript", id: "m-many-300" }));
  await waitFor(() => expect(rows()).toHaveLength(0));
  act(() => go({ name: "meetings" }));
  expect(await screen.findByRole("button", { name: "Planning round 300" })).toBeInTheDocument();
  expect(rows().length).toBeLessThan(backend.state.meetings.length);
});

it("draws the kept dictations in steps, and searches all of them", async () => {
  const user = await renderApp("default", () => {
    backend.state.dictations = Array.from({ length: 200 }, (_, i) => ({
      id: 200 - i,
      createdAtMs: 1_000_000 - i,
      app: null,
      text: `Dictation ${i}`,
      spoken: null,
    }));
  });
  await user.click(screen.getByRole("button", { name: "Dictations" }));
  const entries = () => within(screen.getByRole("main")).queryAllByRole("listitem");
  await waitFor(() => expect(entries()).toHaveLength(STEP));
  scrollNearTheEnd();
  expect(entries()).toHaveLength(2 * STEP);
  // One that is not drawn yet is found.
  await user.type(screen.getByRole("searchbox", { name: "Search your dictations" }), "Dictation 199");
  await waitFor(() => expect(entries()).toHaveLength(1));
  expect(within(entries()[0] as HTMLElement).getByText("Dictation 199")).toBeInTheDocument();
});

it("draws the list of quick notes in steps, and End reaches the last one", async () => {
  backend.reset("quick-notes");
  const like = backend.state.quick.notes[1];
  if (!like) throw new Error("The sample note is gone");
  for (let i = 0; i < 200; i += 1) {
    const doc = { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: `Idea ${i}` }] }] };
    backend.state.quick.notes.push({ ...like, id: `q-many-${i}`, doc, updatedAtMs: like.updatedAtMs - (i + 1) * 60_000_000 });
  }
  const all = backend.state.quick.notes.length;
  render(<TooltipProvider><NoteList search={{ current: null }} menuFor={() => []} /></TooltipProvider>);
  const notes = () => within(screen.getByRole("list", { name: "Notes" })).queryAllByRole("listitem");
  await waitFor(() => expect(notes()).toHaveLength(STEP));
  scrollNearTheEnd();
  expect(notes()).toHaveLength(2 * STEP);
  act(() => within(notes()[0] as HTMLElement).getAllByRole("button")[0]?.focus());
  await userEvent.setup().keyboard("{End}");
  expect(notes()).toHaveLength(all);
  expect(screen.getByRole("button", { name: "Idea 199" })).toHaveFocus();
});
