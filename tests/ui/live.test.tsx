import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { mergeLines } from "@/lib/live-lines";
import type { LiveLine, LiveTranscript } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { makeTranscript } from "./mock/transcripts";
import { button, renderApp } from "./render-app";

const line = (id: number, text: string, settled = true): LiveLine => ({ id, startMs: id * 1000, text, settled });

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
  expect(screen.getAllByText("Speakers are added after you stop.")).toHaveLength(1);
});

it("ignores words from another recording", async () => {
  const { feed } = await openLive("live-starting");
  send({ meetingId: "m-other", lines: [line(0, "Elsewhere")] });
  expect(within(feed).queryByText("Elsewhere")).toBeNull();
});

it("explains when the Mac falls behind and keeps the words", async () => {
  const { feed } = await openLive();
  expect((await within(feed).findAllByRole("listitem")).length).toBeGreaterThan(20);
  send({ state: "behind" });
  expect(screen.getByText("This Mac is catching up. Your recording is not affected.")).toBeVisible();
  send({ state: "off", message: "Live words stopped." });
  expect(screen.getByText("Live words stopped.")).toBeVisible();
  expect(within(feed).getAllByRole("listitem").length).toBeGreaterThan(20);
});

it("stops following when scrolled up, until asked to jump to the latest", async () => {
  const { user, feed } = await openLive();
  Object.defineProperty(feed, "scrollHeight", { configurable: true, value: 3000 });
  send({ lines: [line(50, "New")] });
  expect(feed.scrollTop).toBe(3000);
  feed.scrollTop = 500;
  fireEvent.scroll(feed);
  send({ lines: [line(51, "Newer")] });
  expect(feed.scrollTop).toBe(500);
  await user.click(button("Jump to latest"));
  expect(feed.scrollTop).toBe(3000);
  expect(screen.queryByRole("button", { name: "Jump to latest" })).toBeNull();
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
