import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { groupLiveLines } from "@/features/live/group-live-lines";
import { mergeLines } from "@/lib/live-lines";
import type { LiveLine, LiveSpeaker, LiveTranscript } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { makeTranscript } from "./mock/transcripts";
import { button, renderApp } from "./render-app";
import { resizeAll } from "./setup";

const line = (
  id: number,
  text: string,
  settled = true,
  speaker: LiveSpeaker | null = null,
  startMs = id * 1000,
): LiveLine => ({ id, startMs, text, settled, speaker });

const send = (change: Partial<LiveTranscript>) =>
  act(() => bus.emit("live-transcript", { meetingId: "m-live", state: "on", message: null, lines: [], ...change }));

async function openLive(scenario: Scenario = "live") {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  return { user, feed: await screen.findByRole("log") };
}

it("merges lines by id, in order, and drops the ones taken back", () => {
  const start = [line(1, "one"), line(2, "two", false)];
  expect(mergeLines(start, [line(2, "two!"), line(3, "three", false)]).map((l) => l.text)).toEqual(["one", "two!", "three"]);
  expect(mergeLines(start, [line(2, "", false)]).map((l) => l.id)).toEqual([1]);
  expect(mergeLines([line(1, "a"), line(3, "c")], [line(2, "b")]).map((l) => l.id)).toEqual([1, 2, 3]);
  expect(mergeLines(start, [line(9, "")])).toHaveLength(2);
  expect(mergeLines(start, [])).toBe(start);
});

it("shows words as they are recognised, changing the last line in place", async () => {
  const { feed } = await openLive("live-starting");
  expect(await within(feed).findByText("Getting ready…")).toBeVisible();
  send({});
  expect(within(feed).getByText(/Listening/)).toBeVisible();
  send({ lines: [line(0, "Good mourning", false)] });
  const item = within(feed).getByRole("listitem");
  send({ lines: [line(0, "Good morning, everyone.")] });
  expect(within(feed).getByRole("listitem")).toBe(item);
  expect(item).toHaveTextContent("0:00Good morning, everyone.");
  send({ lines: [line(1, "Erm", false)] });
  send({ lines: [line(1, "", false)] });
  expect(within(feed).getAllByRole("listitem")).toHaveLength(1);
  expect(screen.getAllByText(/^Speakers are (added|checked) after you stop\.$/)).toHaveLength(1);
});

it("ignores words from another recording", async () => {
  const { feed } = await openLive("live-starting");
  send({ meetingId: "m-other", lines: [line(0, "Elsewhere")] });
  expect(within(feed).queryByText("Elsewhere")).toBeNull();
});

it("groups consecutive lines of the same speaker and splits blocks after pauses or 90 s", () => {
  const you: LiveSpeaker = { kind: "you" };
  const s1: LiveSpeaker = { kind: "voice", number: 1 };
  const groups = groupLiveLines([
    line(0, "One", true, you, 0),
    line(1, "Two", true, you, 5_000),
    line(2, "Three", true, you, 26_000),
    line(3, "Four", true, you, 120_000),
    line(4, "Reply", false, s1, 125_000),
    line(5, "Plain A", true, null, 130_000),
    line(6, "Plain B", true, null, 131_000),
  ]);
  expect(groups).toHaveLength(4);
  expect(groups[0]?.blocks).toHaveLength(3);
  expect(groups[0]?.blocks[0]?.lines.map((l) => l.text)).toEqual(["One", "Two"]);
  expect(groups[1]?.hasUnsettled).toBe(true);
  expect(groups[2]?.speaker).toBeNull();
  expect(groups[3]?.speaker).toBeNull();
});

it("shows guessed speaker names, active mark, and keeps null speaker lines plain", async () => {
  const { feed } = await openLive("live-starting");
  send({
    lines: [
      line(0, "Hello", true, { kind: "you" }, 0),
      line(1, "there.", true, { kind: "you" }, 2_000),
      line(2, "Yes", false, { kind: "voice", number: 1 }, 4_000),
      line(3, "Okay", true, { kind: "others" }, 6_000),
      line(4, "Unassigned", true, null, 8_000),
    ],
  });
  expect(within(feed).getAllByText("You")).toHaveLength(1);
  expect(within(feed).getByText("Speaker 1")).toBeVisible();
  expect(within(feed).getByText("Others")).toBeVisible();
  expect(within(feed).getByLabelText("Speaking now")).toBeVisible();
  expect(within(feed).getByText("Unassigned").closest("p")).not.toHaveAttribute("style");
});

it("explains when the Mac falls behind and keeps the words", async () => {
  const { feed } = await openLive();
  expect((await within(feed).findAllByRole("listitem")).length).toBeGreaterThan(10);
  send({ state: "behind" });
  expect(screen.getByText("This Mac is catching up. Your recording is not affected.")).toBeVisible();
  send({ state: "off", message: "Live words stopped." });
  expect(screen.getByText("Live words stopped.")).toBeVisible();
  expect(within(feed).getAllByRole("listitem").length).toBeGreaterThan(10);
});

it("stops following when scrolled up, until asked to go to the latest", async () => {
  const { user, feed } = await openLive();
  Object.defineProperty(feed, "scrollHeight", { configurable: true, value: 3000 });
  send({ lines: [line(50, "New")] });
  expect(feed.scrollTop).toBe(3000);
  feed.scrollTop = 500;
  fireEvent.scroll(feed);
  send({ lines: [line(51, "Newer")] });
  expect(feed.scrollTop).toBe(500);
  await user.click(button("Go to the latest"));
  expect(feed.scrollTop).toBe(3000);
  expect(screen.queryByRole("button", { name: "Go to the latest" })).toBeNull();
});

it("uses the plain layout, with the reason, when live words are off", async () => {
  const user = await renderApp("live-off");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(await screen.findByText(/cannot keep up with the chosen speech model/)).toBeVisible();
  expect(screen.queryByRole("log")).toBeNull();
  expect(button("Stop Recording")).toBeEnabled();
});

it("keeps the words as a draft until the final transcript is saved", async () => {
  const { user } = await openLive();
  await user.click(button("Stop Recording"));
  expect(await screen.findByText("Draft. The final version with speakers is on its way.")).toBeVisible();
  expect(screen.getAllByText(/audit findings/).length).toBeGreaterThan(0);

  const meeting = backend.state.meetings.find((m) => m.id === "m-live");
  const ready = backend.state.meetings.find((m) => m.id === "m-ready");
  if (!meeting || !ready) throw new Error("The meetings are missing");
  meeting.status = "ready";
  backend.state.transcripts.set("m-live", { ...makeTranscript(ready), meeting });
  backend.state.live = null;
  act(() => bus.emit("meetings-changed", null));
  expect(await screen.findByRole("list", { name: "Transcript" })).toBeVisible();
  expect(screen.queryByText(/^Draft/)).toBeNull();
});

it("switches live words on and off in settings", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Recording" }));
  await user.click(screen.getByRole("switch", { name: "Live transcript" }));
  await waitFor(() => expect(backend.state.settings.liveTranscript).toBe(false));
});

it("cannot switch live words on when the Mac is too slow", async () => {
  const user = await renderApp("live-off");
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Recording" }));
  expect(screen.getByRole("switch", { name: "Live transcript" })).toBeDisabled();
  expect(screen.getByText(/isn't powerful enough/)).toBeVisible();
});

it("goes on following when the space for the words changes", async () => {
  const { feed } = await openLive();
  Object.defineProperty(feed, "scrollHeight", { configurable: true, value: 3000 });
  act(resizeAll);
  // Narrower, so the same words are longer: the browser reports a scroll of its own.
  Object.defineProperty(feed, "clientWidth", { configurable: true, value: 300 });
  feed.scrollTop = 500;
  fireEvent.scroll(feed);
  act(resizeAll);
  expect(feed.scrollTop).toBe(3000);
  expect(screen.queryByRole("button", { name: "Go to the latest" })).toBeNull();
});
