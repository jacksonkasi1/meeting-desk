import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const open = async (prepare?: () => void) => {
  const user = await renderApp("default", prepare);
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Writing" }));
  await screen.findByText("Writing memory");
  return user;
};
const settings = () => backend.state.settings;

it("keeps the writing memory off until it is turned on, and says what it keeps", async () => {
  const user = await open();
  expect(settings().writingMemory.on).toBe(false);
  expect(screen.queryByText("My instructions")).toBeNull();
  expect(screen.getByText(/encrypted on this Mac/)).toBeVisible();
  await user.click(screen.getByRole("switch", { name: "Follow my writing style" }));
  await waitFor(() => expect(settings().writingMemory.on).toBe(true));
  await user.type(await screen.findByRole("textbox", { name: "My instructions for every new version" }), "Short sentences.");
  await user.tab();
  await waitFor(() => expect(settings().writingMemory.prompt).toBe("Short sentences."));
  await user.click(screen.getByRole("switch", { name: "Follow my writing style when I dictate" }));
  await waitFor(() => expect(settings().writingMemory.dictation).toBe(true));
});

it("adds, changes and deletes what is remembered", async () => {
  const user = await open(() => {
    const memory = { on: true, dictation: false, prompt: "", notes: [{ kind: "example" as const, text: "Thanks a lot for the quick reply, see you on Monday." }] };
    backend.state.settings = { ...settings(), writingMemory: memory };
  });
  await user.click(button("Add"));
  const dialog = within(await screen.findByRole("dialog", { name: "Add to writing memory" }));
  await user.type(dialog.getByRole("textbox", { name: "The rule" }), "No exclamation marks");
  await user.click(dialog.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(settings().writingMemory.notes[0]).toEqual({ kind: "rule", text: "No exclamation marks" }));
  await user.click(button("Edit this example"));
  const edit = within(await screen.findByRole("dialog", { name: "Edit what is remembered" }));
  await user.type(edit.getByRole("textbox", { name: "The text" }), " Bye.");
  await user.click(edit.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(settings().writingMemory.notes[1]?.text).toMatch(/Monday\. Bye\.$/));
  await user.click(button("Remove this rule"));
  await waitFor(() => expect(settings().writingMemory.notes).toHaveLength(1));
  await user.click(button("Forget All"));
  await waitFor(() => expect(settings().writingMemory.notes).toEqual([]));
});

it("asks before a selected text goes online, and only with a connected model", async () => {
  const user = await open();
  expect(screen.queryByRole("switch", { name: /Write new versions online/ })).toBeNull();
  expect(button(/^Improve Selected Text shortcut/)).toBeVisible();
  user.unhover(document.body);
});

it("offers the online model once one is connected, off at first", async () => {
  const user = await open(() => {
    const { online } = settings();
    backend.state.settings = {
      ...settings(),
      online: { ...online, connected: ["codex"], assistant: { app: "codex", id: "m", name: "Large Model" } },
    };
  });
  const online = screen.getByRole("switch", { name: "Write new versions online with Large Model" });
  expect(online).not.toBeChecked();
  expect(screen.getByText(/is then sent to this online model/)).toBeVisible();
  await user.click(online);
  await waitFor(() => expect(settings().online.rewrites).toBe(true));
});

it("checks typing only once it is turned on, and says what it reads", async () => {
  const user = await open(() => {
    backend.state.settings = { ...settings(), typingCheck: { on: false, grammar: true, words: ["Kubernetes"] } };
  });
  expect(screen.getByText(/reads the text field you are typing in/)).toBeVisible();
  expect(screen.queryByRole("switch", { name: "Check grammar too" })).toBeNull();
  await user.click(screen.getByRole("switch", { name: "Mark mistakes while I type" }));
  await waitFor(() => expect(settings().typingCheck.on).toBe(true));
  await user.click(await screen.findByRole("switch", { name: "Check grammar too" }));
  await waitFor(() => expect(settings().typingCheck.grammar).toBe(false));
  await user.click(button("Remove Kubernetes"));
  await waitFor(() => expect(settings().typingCheck.words).toEqual([]));
});
