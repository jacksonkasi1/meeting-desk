import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import type { Playback } from "@/types";
import { backend } from "./mock/backend";
import { transcriptOf } from "./mock/state";
import { openTranscript, renderApp } from "./render-app";

const MEETING = "Vendor onboarding review";
const BACK = "Back to what is playing";

const rows = () => within(screen.getByRole("list", { name: "Transcript" })).getAllByRole("listitem");
const row = (index: number) => rows()[index] as HTMLElement;
const player = () => within(screen.getByRole("group", { name: "Recording" }));
const position = () => player().getByRole("slider", { name: "Position" });
const heardWord = () => document.querySelector("[data-heard-word]")?.textContent;
const meetingId = () => backend.state.meetings.find((m) => m.title === MEETING)?.id ?? "";
const passages = () => transcriptOf(backend.state, meetingId())?.segments ?? [];

/** As Rust says how far it is. */
const tell = (change: Partial<Playback>) =>
  act(() =>
    backend.emit("playback", {
      meetingId: meetingId(),
      passageId: null,
      playing: true,
      positionMs: 0,
      durationMs: 2_880_000,
      speed: 1,
      ended: false,
      holes: false,
      ...change,
    }),
  );

async function userPlays() {
  fireEvent.click(player().getByRole("button", { name: "Play" }));
  await player().findByRole("button", { name: "Pause" });
}

it("plays and pauses the recording with its button and the space bar", async () => {
  const user = await openTranscript();
  expect(position()).toHaveAttribute("aria-valuetext", "0:00 of 48:00");
  await user.click(player().getByRole("button", { name: "Play" }));
  expect(backend.called("play_meeting")).toEqual([{ meetingId: meetingId(), fromMs: 0, speed: 1 }]);
  expect(await player().findByRole("button", { name: "Pause" })).toBeVisible();

  // With the keyboard on a passage, not on a button.
  act(() => row(0).focus());
  await user.keyboard(" ");
  await waitFor(() => expect(backend.called("pause_playback")).toHaveLength(1));
  expect(player().getByRole("button", { name: "Play" })).toBeVisible();
  await user.keyboard(" ");
  await waitFor(() => expect(backend.called("play_meeting")).toHaveLength(2));
});

it("leaves the space bar to a field", async () => {
  const user = await openTranscript();
  await user.click(within(row(0)).getByRole("button", { name: "Edit text" }));
  await user.type(await screen.findByRole("textbox", { name: "Edit text" }), " a b");
  expect(backend.called("play_meeting")).toHaveLength(0);
});

it("moves by some seconds with the arrow keys on the slider", async () => {
  const user = await openTranscript();
  act(() => position().focus());
  await user.keyboard("{ArrowRight}{ArrowRight}{ArrowLeft}");
  expect(position()).toHaveAttribute("aria-valuetext", "0:05 of 48:00");
  // Paused, nothing is played by moving.
  expect(backend.called("play_meeting")).toHaveLength(0);

  await user.keyboard(" ");
  await waitFor(() =>
    expect(backend.called("play_meeting")).toEqual([{ meetingId: meetingId(), fromMs: 5000, speed: 1 }]),
  );
  await user.keyboard("{ArrowRight}");
  await waitFor(() => expect(backend.called("play_meeting")).toHaveLength(2));
  expect(Number(backend.called("play_meeting")[1]?.fromMs)).toBeGreaterThanOrEqual(10_000);
});

it("remembers the speed", async () => {
  const user = await openTranscript();
  await user.click(player().getByRole("button", { name: "Speed, 1 times" }));
  await user.click(player().getByRole("button", { name: "Speed, 1.25 times" }));
  expect(player().getByRole("button", { name: "Speed, 1.5 times" })).toHaveTextContent("1.5×");
  expect(localStorage.getItem("playback-speed")).toBe("1.5");
  await user.click(player().getByRole("button", { name: "Play" }));
  expect(backend.called("play_meeting")[0]?.speed).toBe(1.5);
  await user.click(player().getByRole("button", { name: "Speed, 1.5 times" }));
  await waitFor(() => expect(backend.called("set_playback_speed")).toEqual([{ speed: 2 }]));
});

it("moves the player to a passage by its time and marks what is heard", async () => {
  const user = await openTranscript();
  expect(rows().some((item) => item.hasAttribute("aria-current"))).toBe(false);
  await user.click(within(row(1)).getByRole("button", { name: /^Move the player to/ }));
  await waitFor(() => expect(row(1)).toHaveAttribute("aria-current", "true"));
  expect(row(0)).not.toHaveAttribute("aria-current");
  expect(heardWord()).toBe("Sure");
  expect(backend.called("play_meeting")).toHaveLength(0);
});

it("marks the word being said, and draws only that passage again", async () => {
  await openTranscript();
  const tamil = passages()[2];
  if (!tamil) throw new Error("No Tamil passage");
  const { startMs, endMs, text } = tamil;
  tell({ positionMs: startMs, playing: false });
  // Nothing was played or moved by a person yet, so nothing is marked.
  expect(heardWord()).toBeUndefined();

  await userPlays();
  await act(() => backend.invoke("pause_playback", {}));
  tell({ positionMs: startMs, playing: false });
  await waitFor(() => expect(row(2)).toHaveAttribute("aria-current", "true"));
  expect(heardWord()).toBe("மூன்றாவது");

  const changed = new Set<Element>();
  const watcher = new MutationObserver((records) => {
    for (const record of records) {
      const at = record.target instanceof Element ? record.target : record.target.parentElement;
      const item = at?.closest("[role=listitem]");
      if (item) changed.add(item);
    }
  });
  const list = screen.getByRole("list", { name: "Transcript" });
  watcher.observe(list, { subtree: true, childList: true, characterData: true, attributes: true });
  const words = text.replace(/[.,]/g, "").split(" ");
  tell({ positionMs: startMs + (endMs - startMs) / 2, playing: false });
  await waitFor(() => expect(words.slice(3, -3)).toContain(heardWord()));
  tell({ positionMs: endMs - 1, playing: false });
  await waitFor(() => expect(heardWord()).toBe(words.at(-1)));
  watcher.disconnect();
  expect([...changed]).toEqual([row(2)]);
  // The whole passage is still there, letter for letter.
  expect(row(2)).toHaveTextContent(text);
});

it("follows what is heard until a person scrolls away, and comes back", async () => {
  const user = await openTranscript();
  await user.click(within(row(1)).getByRole("button", { name: /^Move the player to/ }));
  await waitFor(() => expect(row(1)).toHaveAttribute("aria-current", "true"));
  const list = screen.getByTestId("transcript-scroller");

  // A scroll that the page made itself does not count.
  fireEvent.scroll(list);
  expect(screen.queryByRole("button", { name: BACK })).toBeNull();

  // jsdom has no layout: every passage is out of sight as soon as a person scrolls.
  fireEvent.wheel(list);
  fireEvent.scroll(list);
  await user.click(await screen.findByRole("button", { name: BACK }));
  expect(screen.queryByRole("button", { name: BACK })).toBeNull();

  fireEvent.wheel(list);
  fireEvent.scroll(list);
  expect(await screen.findByRole("button", { name: BACK })).toBeVisible();
  // Moving the sound follows again as well.
  await user.click(within(row(0)).getByRole("button", { name: /^Move the player to/ }));
  expect(screen.queryByRole("button", { name: BACK })).toBeNull();
});

it("shows the end and whatever stops it from outside", async () => {
  await openTranscript();
  await userPlays();
  await act(() => backend.invoke("pause_playback", {}));
  tell({ playing: false, ended: true, positionMs: 2_880_000 });
  expect(await player().findByRole("button", { name: "Play" })).toBeVisible();
  expect(position()).toHaveAttribute("aria-valuetext", "48:00 of 48:00");
  // From the end it starts again.
  await userPlays();
  expect(backend.called("play_meeting").at(-1)?.fromMs).toBe(0);
  // A recording began, or the sound was taken away.
  await act(() => backend.invoke("stop_playback", {}));
  expect(await player().findByRole("button", { name: "Play" })).toBeVisible();
});

it("says once when part of the audio cannot be read", async () => {
  await openTranscript();
  await userPlays();
  tell({ holes: true, positionMs: 1000 });
  tell({ holes: true, positionMs: 1250 });
  expect(await screen.findAllByText("Part of the audio can't be read. It plays as silence.")).toHaveLength(1);
  expect(player().getByRole("button", { name: "Pause" })).toBeVisible();
});

it("pauses when the transcript is left for another part of the meeting", async () => {
  const user = await openTranscript();
  await userPlays();
  await user.click(screen.getByRole("tab", { name: "My notes" }));
  await waitFor(() => expect(backend.called("pause_playback")).toHaveLength(1));
  expect(backend.called("stop_playback")).toHaveLength(0);
});

it("deletes the audio after a question that says what is lost", async () => {
  const user = await openTranscript();
  await userPlays();
  await user.click(player().getByRole("button", { name: "More about the audio" }));
  await user.click(await screen.findByRole("menuitem", { name: "Delete Audio…" }));
  const question = await screen.findByRole("alertdialog", { name: "Delete the audio of this meeting?" });
  expect(question).toHaveTextContent("you can't play or transcribe it again");
  expect(question).toHaveTextContent("The transcript, summary and notes stay.");
  expect(backend.called("pause_playback")).toHaveLength(1);
  expect(backend.called("delete_meeting_audio")).toHaveLength(0);

  await user.click(within(question).getByRole("button", { name: "Cancel" }));
  expect(screen.getByRole("group", { name: "Recording" })).toBeVisible();

  await user.click(player().getByRole("button", { name: "More about the audio" }));
  await user.click(await screen.findByRole("menuitem", { name: "Delete Audio…" }));
  await user.click(await screen.findByRole("button", { name: "Delete Audio" }));
  await waitFor(() => expect(screen.queryByRole("group", { name: "Recording" })).toBeNull());
  expect(backend.called("delete_meeting_audio")).toEqual([{ meetingId: meetingId() }]);
  // Nothing offers the sound any more, and the words are all there.
  expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Move the player to/ })).toBeNull();
  expect(row(0)).toHaveTextContent("Good morning, everyone.");
});

it("has no player and offers no sound where there is no audio", async () => {
  const user = await renderApp("default", () => {
    for (const meeting of backend.state.meetings) meeting.audioState = "disposed";
  });
  await user.click(await screen.findByRole("button", { name: MEETING }));
  await screen.findByRole("list", { name: "Transcript" });
  expect(screen.queryByRole("group", { name: "Recording" })).toBeNull();
  expect(screen.queryByRole("slider")).toBeNull();
  expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
  act(() => row(0).focus());
  await user.keyboard(" ");
  expect(backend.called("play_meeting")).toHaveLength(0);
  expect(backend.called("playback_state")).toHaveLength(0);
});
