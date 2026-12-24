import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useAssistant } from "@/stores/assistant";
import { useNav } from "@/stores/nav";
import { answered, button, chip, field, openEarlier, openPanel, pane, panel } from "./assistant-helpers";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { renderApp } from "./render-app";

const asked = () => backend.called("ask_assistant").map(({ ask }) => ask);

it("opens and closes with the keyboard, and gives the keyboard back", async () => {
  const user = await renderApp("assistant-empty");
  const row = await screen.findByRole("button", { name: "Weekly operations sync" });
  row.focus();
  await user.keyboard("{Meta>}j{/Meta}");
  expect(field()).toHaveFocus();
  await user.keyboard("Half a thought{Escape}");
  expect(panel()).toBeVisible();
  await user.clear(field());
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("complementary", { name: "Assistant" })).toBeNull();
  expect(row).toHaveFocus();
});

it("opens from the header of a meeting and stays while going elsewhere", async () => {
  const user = await renderApp("assistant-empty");
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  await user.click(await within(screen.getByRole("main")).findByRole("button", { name: "Assistant" }));
  expect(chip()).toHaveTextContent("This meeting");
  await user.type(field(), "Not sent yet");
  await user.click(button("Settings"));
  expect(field()).toHaveValue("Not sent yet");
  expect(chip()).toHaveTextContent("All meetings");
});

it("answers a question, writing as it goes, and offers to stop", async () => {
  const user = await openPanel("assistant-empty");
  await user.type(field(), "What was decided?{Enter}");
  expect(asked()).toEqual([{
    conversationId: null,
    text: "What was decided?",
    scope: { kind: "meetings", ids: ["m-review"] },
    focus: expect.objectContaining({ meetingId: "m-review", selection: null }),
  }]);
  expect(field()).toHaveValue("");
  expect(await screen.findByRole("button", { name: "Stop" })).toBeVisible();
  expect(await answered()).toBeVisible();
  expect(pane().getByText("Start the contract review")).toBeVisible();
  // Only the finished answer is read out.
  const live = panel().querySelector("[aria-live]");
  expect(live).toHaveTextContent(/^The team agreed on two things/);
  expect(live).not.toHaveTextContent("[1]");
});

it("says what it is doing before there are words", async () => {
  const user = await openPanel("assistant-writing");
  const answer = backend.state.assistant.conversations[0]?.messages[1];
  Object.assign(answer ?? {}, { text: "", state: { kind: "reading" } });
  await openEarlier(user, "What was decided?");
  expect(pane().getByText("Reading your meetings…")).toBeVisible();
});

it("shows words as they arrive, and can be stopped and tried again", async () => {
  const user = await openPanel("assistant-writing");
  await openEarlier(user, "What was decided?");
  act(() => bus.emit("assistant-writing", { conversationId: "c-1", messageId: "a-1", text: "Only **the first" }));
  expect(pane().getByText("the first").tagName).toBe("STRONG");
  act(() => bus.emit("assistant-writing", { conversationId: "c-other", messageId: "a-1", text: "Elsewhere" }));
  expect(pane().queryByText("Elsewhere")).toBeNull();
  await user.type(field(), "Next{Enter}");
  expect(asked()).toHaveLength(0);
  await user.click(button("Stop"));
  expect(await pane().findByText("Stopped")).toBeVisible();
  expect(field()).toHaveValue("Next");
  await user.click(pane().getByRole("button", { name: "Try again" }));
  expect(await pane().findByText("Start the contract review")).toBeVisible();
});

it("says what went wrong and tries again", async () => {
  const user = await openPanel("assistant-failed");
  await openEarlier(user, "What was decided?");
  expect(await pane().findByRole("alert")).toHaveTextContent("There wasn't enough free memory to answer.");
  await user.click(pane().getByRole("button", { name: "Try again" }));
  expect(backend.called("retry_assistant")).toEqual([{ messageId: "a-1" }]);
  expect(await pane().findByText("Start the contract review")).toBeVisible();
});

it("keeps a question that could not be asked", async () => {
  const user = await openPanel("assistant-empty");
  backend.failNext("ask_assistant", { code: "disk_full", message: "The disk is full.", action: null });
  await user.type(field(), "What was decided?{Enter}");
  expect(await pane().findByRole("alert")).toHaveTextContent("The disk is full.");
  expect(field()).toHaveValue("What was decided?");
});

it("starts a new line with Shift, and does not send while words are composed", async () => {
  const user = await openPanel("assistant-empty");
  await user.type(field(), "One{Shift>}{Enter}{/Shift}Two");
  expect(field()).toHaveValue("One\nTwo");
  fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
  fireEvent.keyDown(field(), { key: "Enter", keyCode: 229 });
  expect(asked()).toHaveLength(0);
});

it("keeps everything when it takes the whole window and comes back", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.type(field(), "And then");
  await user.click(button("Use the full window"));
  const main = screen.getByRole("main", { name: "Assistant" });
  expect(within(main).getByText("Start the contract review")).toBeVisible();
  expect(field()).toHaveValue("And then");
  // Beside no page, the meeting has its name.
  expect(chip()).toHaveTextContent("Vendor onboarding review");
  expect(button("Assistant")).toHaveAttribute("aria-current", "page");
  await user.click(button("Show beside the page"));
  expect(useNav.getState().route).toMatchObject({ name: "transcript", id: "m-review" });
  expect(field()).toHaveValue("And then");
  expect(pane().getByText("Start the contract review")).toBeVisible();
  expect(backend.called("get_conversation")).toHaveLength(1);
});

it("asks about all meetings when opened from the sidebar", async () => {
  const user = await renderApp("assistant-empty");
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  await user.click(within(screen.getByRole("navigation", { name: "Main" })).getByRole("button", { name: "Assistant" }));
  expect(chip()).toHaveTextContent("All meetings");
  await user.click(button("Close the Assistant"));
  expect(useNav.getState().route).toMatchObject({ name: "transcript", id: "m-review" });
  expect(screen.queryByRole("textbox", { name: "Ask the Assistant" })).toBeNull();
});

it("leads from a source to the passage", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.click(button("Source 1: Vendor onboarding review, Speaker 2, 4:49"));
  expect(useNav.getState().route).toEqual({ name: "transcript", id: "m-review", part: "transcript", segmentId: "m-review-g6" });
});

it("lists the sources of an answer when asked", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  expect(screen.queryByRole("list", { name: "Sources" })).toBeNull();
  await user.click(button("3 sources"));
  const list = within(screen.getByRole("list", { name: "Sources" }));
  await user.click(list.getByRole("button", { name: /Incident review/ }));
  expect(useNav.getState().route).toMatchObject({ id: "m-done", segmentId: "m-done-g3" });
});

it("copies an answer without its numbers, and answers again", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.click(pane().getByRole("button", { name: "Copy" }));
  const copied = await navigator.clipboard.readText();
  expect(copied).toContain("**Start the contract review** for the first two vendors\n");
  expect(copied).not.toMatch(/\[\d/);
  await user.click(button("Answer again"));
  expect(backend.called("retry_assistant")).toEqual([{ messageId: "a-1" }]);
});

it("stays at the end unless a person scrolled up", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  const box = screen.getByRole("group", { name: "Conversation" });
  Object.defineProperty(box, "scrollHeight", { configurable: true, value: 3000 });
  expect(screen.queryByRole("button", { name: "Go to the latest" })).toBeNull();
  box.scrollTop = 100;
  fireEvent.scroll(box);
  await user.click(button("Go to the latest"));
  expect(box.scrollTop).toBe(3000);
  expect(screen.queryByRole("button", { name: "Go to the latest" })).toBeNull();
});

it("explains itself without a model", async () => {
  const user = await openPanel("no-summary-model");
  expect(screen.queryByRole("textbox", { name: "Ask the Assistant" })).toBeNull();
  await user.click(pane().getByRole("button", { name: "Open AI Models" }));
  expect(useNav.getState().route).toEqual({ name: "models", show: "summaries" });
});

it("answers while a recording goes on", async () => {
  const user = await openPanel("recording", false);
  await user.type(field(), "What about hiring?{Enter}");
  await waitFor(() => expect(asked()).toHaveLength(1));
  expect(field()).toHaveValue("");
});

it("remembers its width, changed with the keyboard", async () => {
  await openPanel("assistant-empty");
  const edge = screen.getByRole("separator", { name: "Width of the Assistant" });
  const before = Number(edge.getAttribute("aria-valuenow"));
  fireEvent.keyDown(edge, { key: "ArrowLeft" });
  expect(Number(edge.getAttribute("aria-valuenow"))).toBeGreaterThan(before);
  expect(localStorage.getItem("assistant-width")).toBe(edge.getAttribute("aria-valuenow"));
  fireEvent.doubleClick(edge);
  expect(edge).toHaveAttribute("aria-valuenow", String(before));
});

it("keeps nothing that was said in storage", async () => {
  const user = await openPanel();
  await openEarlier(user, "What was decided?");
  await user.type(field(), "Secret");
  expect(JSON.stringify({ ...localStorage })).not.toMatch(/Secret|decided|vendor/i);
  await waitFor(() => expect(useAssistant.getState().draft).toBe("Secret"));
});
