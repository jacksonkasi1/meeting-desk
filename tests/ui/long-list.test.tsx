import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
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

beforeEach(() => vi.stubGlobal("IntersectionObserver", EndWatcher));
afterEach(() => {
  watching = [];
  vi.unstubAllGlobals();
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
