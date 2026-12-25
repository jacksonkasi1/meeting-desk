import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { groupLiveLines, sameGroup } from "@/features/live/group-live-lines";
import { readPlace, returnTo } from "@/features/transcript/talk-place";
import { api } from "@/services/api";
import { go } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { LiveLine } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { makeTranscript } from "./mock/transcripts";
import { button, renderApp } from "./render-app";

const HEIGHT = 100;
afterEach(() => vi.restoreAllMocks());

/** Blocks of 100 px below each other, in the page or by themselves. */
function layOut() {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const scroller = this.closest("[role=log], [role=tabpanel], [data-scroller]");
    const at = scroller ? [...scroller.querySelectorAll("[data-start-ms]")].indexOf(this) : -1;
    return at < 0 || !scroller ? new DOMRect() : new DOMRect(0, at * HEIGHT - scroller.scrollTop, 500, HEIGHT);
  });
}

function talk(startsMs: number[]): HTMLElement {
  const scroller = document.createElement("div");
  scroller.dataset.scroller = "";
  scroller.innerHTML = startsMs.map((ms) => `<p data-start-ms="${ms}"></p>`).join("");
  return scroller;
}

async function openRecording() {
  const user = await renderApp("live");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  return { user, feed: await screen.findByRole("log") };
}

const thoughts = () => screen.getByRole("tab", { name: "My notes" });

it("finds the words at the top and puts them back at the same height", () => {
  layOut();
  const before = talk([0, 10_000, 20_000, 30_000]);
  before.scrollTop = 230;
  const place = readPlace(before);
  expect(place).toEqual({ atMs: 20_000, offset: -30 });
  if (!place) throw new Error("Nothing was in view");
  // Written anew, the same moment is somewhere else.
  const after = talk([0, 5_000, 12_000, 19_000, 32_000]);
  returnTo(after, place);
  expect(after.scrollTop).toBe(330);
  expect(readPlace(talk([]))).toBeNull();
});

it("shows the same words after stopping as before", async () => {
  const { user, feed } = await openRecording();
  layOut();
  act(() => {
    feed.scrollTop = 230;
    feed.dispatchEvent(new Event("scroll"));
  });
  const place = readPlace(feed);
  expect(place?.atMs).toBeGreaterThan(0);
  await user.click(button("Stop Recording"));
  await screen.findByText(/^Draft\. The final version/);
  await waitFor(() => expect(readPlace(screen.getByRole("tabpanel"))).toEqual(place));
});

it("keeps the tab although a last level arrives after the stop", async () => {
  const { user } = await openRecording();
  await user.click(thoughts());
  const { status } = useRecording.getState();
  await act(async () => {
    await api.stopRecording();
    go({ name: "transcript", id: "m-live" });
    useRecording.getState().apply(status);
  });
  // The page of the finished meeting has taken the place of the recording's. The control in
  // the top bar follows the recorder, and that still reports its last level here.
  await waitFor(() => expect(screen.getAllByRole("tab")[0]).toHaveTextContent("Summary"));
  await waitFor(() => expect(thoughts()).toHaveAttribute("aria-selected", "true"));
});

it("stays on the tab when the recording stops and when the transcript arrives", async () => {
  const { user } = await openRecording();
  await user.click(thoughts());
  await user.click(button("Stop Recording"));
  await waitFor(() => expect(screen.queryByRole("timer")).toBeNull());
  await waitFor(() => expect(thoughts()).toHaveAttribute("aria-selected", "true"));
  const panel = screen.getByRole("tabpanel", { name: "My notes" });

  const meeting = backend.state.meetings.find((m) => m.id === "m-live");
  const ready = backend.state.meetings.find((m) => m.id === "m-ready");
  if (!meeting || !ready) throw new Error("The meetings are missing");
  meeting.status = "ready";
  backend.state.transcripts.set("m-live", { ...makeTranscript(ready), meeting });
  backend.state.live = null;
  act(() => bus.emit("meetings-changed", null));
  await screen.findByRole("button", { name: "Find in transcript" });
  expect(thoughts()).toHaveAttribute("aria-selected", "true");
  // The same panel, so that nobody loses the cursor while writing.
  expect(screen.getByRole("tabpanel", { name: "My notes" })).toBe(panel);
});

it("gives My notes all of the page", async () => {
  const { user, feed } = await openRecording();
  const other = feed.closest("[role=tabpanel]")?.parentElement?.parentElement;
  expect(other).not.toHaveClass("hidden");
  await user.click(thoughts());
  expect(other).toHaveClass("hidden");
});

it("draws only the group that changed while words arrive", () => {
  const line = (id: number, text: string, number: number): LiveLine => ({
    id,
    text,
    startMs: id * 1000,
    settled: true,
    speaker: { kind: "voice", number },
  });
  const first = line(1, "one", 1);
  const before = groupLiveLines([first, line(2, "two", 2)]);
  const after = groupLiveLines([first, line(2, "two!", 2)]);
  expect(before.map((group, at) => !!after[at] && sameGroup(group, after[at]))).toEqual([true, false]);
});

it("names who is speaking for a screen reader", async () => {
  const { feed } = await openRecording();
  expect(await within(feed).findByRole("img", { name: "Speaking now" })).toBeVisible();
});
