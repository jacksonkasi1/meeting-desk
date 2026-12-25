import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, it } from "vitest";
import "@/features/notes/editor/notes-editor";
import { Notetaker } from "@/features/notetaker/notetaker";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { refused } from "./window-access";

const button = (name: string | RegExp) => screen.findByRole("button", { name });
const field = () => screen.findByRole("textbox", { name: "Ask anything" });
const chat = () => screen.getByRole("region", { name: "Quick chat" });
const edge = () => screen.getByRole("separator", { name: "Height of the chat" });
const asked = () => backend.called("ask_assistant").map(({ ask }) => ask);
/** The answer is written word by word, which takes a while on a busy machine. */
const talk = () => within(within(chat()).getByRole("group", { name: "Conversation" }));
const answered = async () =>
  within(await within(chat()).findByRole("group", { name: "Conversation" })).findByText(/The portal outage was discussed/, undefined, { timeout: 4000 });
const height = () => Number(edge().getAttribute("aria-valuenow"));

async function show(prepare?: () => void) {
  history.replaceState(null, "", "/notetaker.html");
  backend.reset("live");
  prepare?.();
  const user = userEvent.setup();
  render(<Notetaker />);
  await screen.findByRole("heading", { name: "Board preparation" });
  // The notes take the keyboard once when they have loaded; a person asks after that.
  await screen.findByRole("textbox", { name: "My notes" });
  await waitFor(() => expect(backend.called("dictation_field")).not.toHaveLength(0));
  return user;
}

it("opens when a person turns to the field, and says what can be asked", async () => {
  const user = await show();
  expect(screen.queryByRole("separator", { name: "Height of the chat" })).toBeNull();
  await user.click(await field());
  expect(within(chat()).getByText("Ask about this meeting")).toBeVisible();
  expect(edge()).toBeVisible();
  expect(screen.getByRole("tab", { name: "My notes" })).toBeVisible();
  expect(asked()).toHaveLength(0);
});

it("answers above the field while the meeting stays, and goes on in the same conversation", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  expect(asked()).toEqual([expect.objectContaining({ conversationId: null, text: "Who is late?", scope: { kind: "meetings", ids: ["m-live"] } })]);
  expect(await field()).toHaveValue("");
  expect(await within(chat()).findByText("Who is late?")).toBeVisible();
  expect(await within(chat()).findByRole("button", { name: "Stop" })).toBeVisible();
  expect(await answered()).toBeVisible();
  expect(within(chat()).getByRole("button", { name: "Copy" })).toBeInTheDocument();
  expect(within(chat()).getByText("3 sources")).toBeVisible();
  // The meeting was not replaced.
  expect(screen.getByRole("tab", { name: "My notes" })).toHaveAttribute("aria-selected", "true");
  // The suggestion has given way to the conversation.
  expect(screen.queryByRole("button", { name: "What did I miss?" })).toBeNull();
  await user.type(await field(), "And who else?{Enter}");
  await waitFor(() => expect(asked()).toHaveLength(2));
  expect(asked()[1]).toMatchObject({ conversationId: expect.any(String), text: "And who else?" });
  expect(backend.called("ask_assistant")).toHaveLength(2);
});

it("asks the suggestion with one click, and Escape hides the chat from anywhere", async () => {
  const user = await show();
  await user.click(await button("What did I miss?"));
  expect(asked()).toEqual([expect.objectContaining({ text: "What did I miss?" })]);
  expect(await answered()).toBeVisible();
  expect(await field()).toHaveFocus();
  await user.click(screen.getByRole("textbox", { name: "My notes" }));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("separator", { name: "Height of the chat" })).toBeNull();
  expect(screen.getByRole("textbox", { name: "My notes" })).toBeVisible();
});

it("changes its height by dragging and by the keys, and remembers it", async () => {
  const user = await show();
  await user.click(await field());
  const usual = height();
  fireEvent.pointerDown(edge(), { button: 0, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(edge(), { clientY: 240, pointerId: 1 });
  expect(height()).toBe(usual + 60);
  fireEvent.pointerUp(edge(), { pointerId: 1 });
  expect(localStorage.getItem("quick-chat-height")).toBe(String(usual + 60));
  expect(chat().style.height).toBe(`${usual + 60}px`);
  edge().focus();
  await user.keyboard("{ArrowUp}");
  expect(height()).toBe(usual + 76);
  await user.keyboard("{ArrowDown}{ArrowDown}");
  expect(height()).toBe(usual + 44);
  await user.keyboard("{Home}");
  expect(height()).toBe(Number(edge().getAttribute("aria-valuemin")));
  await user.keyboard("{End}");
  expect(height()).toBe(Number(edge().getAttribute("aria-valuemax")));
  expect(edge()).toHaveAttribute("aria-orientation", "horizontal");
  await user.dblClick(edge());
  expect(height()).toBe(usual);
});

it("opens at the height it was left at", async () => {
  const user = await show(() => localStorage.setItem("quick-chat-height", "320"));
  await user.click(await field());
  expect(height()).toBe(320);
});

it("expands to the whole conversation and comes back with everything", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await answered();
  await user.type(await field(), "Half a thought");
  await user.click(await button("Open the full chat"));
  const full = screen.getByRole("region", { name: "Assistant" });
  expect(within(full).getByText(/The portal outage was discussed/)).toBeVisible();
  expect(screen.getByRole("textbox", { name: "Ask the Assistant" })).toHaveValue("Half a thought");
  expect(screen.queryByRole("region", { name: "Quick chat" })).toBeNull();
  await user.click(await button("Back to the meeting"));
  expect(talk().getByText(/The portal outage was discussed/)).toBeVisible();
  expect(await field()).toHaveValue("Half a thought");
  expect(await field()).toHaveFocus();
  expect(backend.called("ask_assistant")).toHaveLength(1);
});

it("hides with its button or Escape, and keeps the conversation and what is typed", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await answered();
  await user.type(await field(), "Not sent");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("separator", { name: "Height of the chat" })).toBeNull();
  expect(await field()).toHaveValue("Not sent");
  expect(screen.getByRole("tab", { name: "My notes" })).toBeVisible();
  await user.click(await field());
  expect(talk().getByText(/The portal outage was discussed/)).toBeVisible();
  await user.click(await button("Hide the chat"));
  expect(screen.queryByRole("group", { name: "Conversation" })).toBeNull();
  expect(await field()).toHaveValue("Not sent");
  expect(backend.called("ask_assistant")).toHaveLength(1);
});

it("says calmly that an answer came while it was hidden", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await user.click(await button("Hide the chat"));
  expect(await button("Writing…")).toBeVisible();
  const news = await screen.findByRole("button", { name: "New answer" }, { timeout: 4000 });
  await user.click(news);
  expect(talk().getByText(/The portal outage was discussed/)).toBeVisible();
  await user.click(await button("Hide the chat"));
  expect(screen.queryByRole("button", { name: "New answer" })).toBeNull();
});

it("starts a new conversation in place", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await answered();
  await user.click(await button("New conversation"));
  expect(within(chat()).getByText("Ask about this meeting")).toBeVisible();
  expect(await field()).toHaveFocus();
  await user.type(await field(), "Again{Enter}");
  await waitFor(() => expect(asked()).toHaveLength(2));
  expect(asked()[1]).toMatchObject({ conversationId: null, text: "Again" });
});

it("keeps a question that could not be asked, and says why", async () => {
  const user = await show();
  backend.failNext("ask_assistant", { code: "disk_full", message: "The disk is full.", action: null });
  await user.type(await field(), "Who is late?{Enter}");
  expect(await within(chat()).findByRole("alert")).toHaveTextContent("The disk is full.");
  expect(await field()).toHaveValue("Who is late?");
});

it("shows an answer that failed, and tries again", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await answered();
  const conversation = backend.state.assistant.conversations[0];
  const answer = conversation?.messages.at(-1);
  Object.assign(answer ?? {}, { text: "", sources: [], state: { kind: "failed", error: { code: "insufficient_memory", message: "There wasn't enough free memory to answer.", action: null } } });
  act(() => bus.emit("assistant-changed", conversation?.info.id));
  expect(await within(chat()).findByRole("alert")).toHaveTextContent("There wasn't enough free memory to answer.");
  await user.click(within(chat()).getByRole("button", { name: "Try again" }));
  expect(backend.called("retry_assistant")).toHaveLength(1);
  expect(await answered()).toBeVisible();
});

it("says what is needed when no model can answer, and asks nothing", async () => {
  const user = await show(() => {
    for (const model of backend.state.models) {
      if (model.descriptor.purpose === "summary") Object.assign(model, { status: { kind: "notInstalled" }, loaded: false, diskBytes: 0 });
    }
  });
  await user.click(await field());
  expect(await within(chat()).findByText(/The Assistant needs a model/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "What did I miss?" })).toBeNull();
  await user.type(await field(), "Who is late?{Enter}");
  expect(asked()).toHaveLength(0);
  expect(await field()).toHaveValue("Who is late?");
});

it("stops the recording from beside the field", async () => {
  const user = await show();
  await user.click(await field());
  await user.click(await button("Stop the recording"));
  await waitFor(() => expect(backend.called("stop_recording")).toHaveLength(1));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Stop the recording" })).toBeNull());
  expect(chat()).toBeVisible();
});

it("has nothing a screen reader would stumble over", async () => {
  const user = await show();
  await user.type(await field(), "Who is late?{Enter}");
  await answered();
  const { violations } = await axe.run(chat(), { rules: { "color-contrast": { enabled: false } } });
  expect(violations).toEqual([]);
});

// Rust refuses the rest to this window, so in the app it would fail.
afterEach(() => {
  expect(refused("notetaker")).toEqual([]);
});
