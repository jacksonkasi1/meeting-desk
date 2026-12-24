import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { openSource } from "@/features/assistant/open-place";
import { useNav } from "@/stores/nav";
import type { AssistantSource, LiveLine } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, renderApp } from "./render-app";

const line = (id: number, text: string, startMs: number, settled = true): LiveLine => ({
  id,
  startMs,
  text,
  settled,
  speaker: { kind: "you" },
});
const LINES = [line(0, "Rent is due.", 0), line(1, "The key is with Asha.", 60_000), line(2, "Now", 120_000, false)];

async function openLive() {
  const user = await renderApp("live-starting");
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  const feed = await screen.findByRole("log");
  act(() => bus.emit("live-transcript", { meetingId: "m-live", state: "on", message: null, lines: LINES }));
  return { user, feed };
}

const source = (part: AssistantSource["part"], startMs: number | null): AssistantSource => ({
  number: 1,
  meetingId: "m-live",
  meetingTitle: "Board preparation",
  part,
  segmentId: null,
  startMs,
  speaker: "You",
  excerpt: "",
});
const tab = (name: string) => screen.getByRole("tab", { name });
const block = (text: string) => screen.getByText(text).closest<HTMLElement>("[data-block]");

it("leads from a source of the running meeting to its time on the recording page", async () => {
  const { user, feed } = await openLive();
  await user.click(tab("My thoughts"));
  act(() => openSource(source("transcript", 61_000)));
  expect(useNav.getState().route.name).toBe("recording");
  expect(tab("Transcript")).toHaveAttribute("aria-selected", "true");
  expect(screen.getByText("The key is with Asha.").closest("p")).toHaveClass("bg-accent-soft");
  // It no longer follows the end, or the place would be gone with the next word.
  expect(await within(feed.parentElement ?? feed).findByRole("button", { name: "Go to the latest" })).toBeVisible();
  act(() => openSource(source("notes", null)));
  expect(tab("My thoughts")).toHaveAttribute("aria-selected", "true");
});

it("adds what is dropped while recording to My thoughts, and stays on the recording", async () => {
  await openLive();
  const items = [{ kind: "document", name: "plan.pdf", path: "/Users/me/plan.pdf" }];
  await act(async () => bus.emit("files-dropped", { items, x: 10, y: 10 }));
  await waitFor(() => expect(backend.called("add_note_file")).toHaveLength(1));
  expect(useNav.getState().route.name).toBe("recording");
  expect(tab("My thoughts")).toHaveAttribute("aria-selected", "true");
  expect(await screen.findByRole("group", { name: "plan.pdf" })).toBeVisible();
});

it("offers what can be done with live words, and marks who speaks", async () => {
  const { user, feed } = await openLive();
  expect(feed).toHaveAttribute("data-ask", "transcript");
  expect(screen.getByText("Now").closest("p")).toHaveClass("ring-1");
  expect(screen.getByText("Rent is due.").closest("p")).not.toHaveClass("ring-1");
  fireEvent.contextMenu(block("Rent is due.") ?? feed);
  await user.click(await screen.findByRole("menuitem", { name: "Copy text" }));
  expect(await navigator.clipboard.readText()).toBe("Rent is due.");
});

it("switches the views with ⌘1, ⌘2 and ⌘3", async () => {
  await openLive();
  for (const [key, name] of [["1", "My thoughts"], ["3", "Summary"], ["2", "Transcript"]] as const) {
    fireEvent.keyDown(document.body, { key, metaKey: true });
    expect(tab(name)).toHaveAttribute("aria-selected", "true");
  }
});

it("keeps the width of My thoughts beside the words", async () => {
  const { user } = await openLive();
  await user.click(button("Show side by side"));
  const edge = screen.getByRole("separator", { name: "Width of My thoughts" });
  const before = Number(edge.getAttribute("aria-valuenow"));
  fireEvent.keyDown(edge, { key: "ArrowLeft" });
  expect(Number(edge.getAttribute("aria-valuenow"))).toBeGreaterThan(before);
  expect(localStorage.getItem("thoughts-width")).toBe(edge.getAttribute("aria-valuenow"));
});

it("shows the scroll bar of what is moved, for a moment", async () => {
  const { feed } = await openLive();
  fireEvent.scroll(feed);
  expect(feed).toHaveAttribute("data-scrolling");
  await waitFor(() => expect(feed).not.toHaveAttribute("data-scrolling"), { timeout: 2000 });
});

it("shows an open meeting's recording in the Finder", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  await user.click(await screen.findByRole("button", { name: "More actions" }));
  await user.click(await screen.findByRole("menuitem", { name: "Show Recording in Finder" }));
  expect(backend.called("reveal_meeting_audio")).toEqual([{ id: "m-review" }]);
});
