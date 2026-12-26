import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { RewriteCard } from "@/features/rewrite/rewrite-card";
import { countText, pieces } from "@/features/rewrite/marked";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { rewriteCard } from "./mock/commands-rewrite";
import type { Scenario } from "./mock/state";
import { refused } from "./window-access";

const button = (name: string | RegExp) => screen.getByRole("button", { name });

async function show(scenario: Scenario = "default", prepare?: () => void) {
  history.replaceState(null, "", "/rewrite.html");
  backend.reset(scenario);
  prepare?.();
  const user = userEvent.setup();
  render(<RewriteCard />);
  await screen.findByRole("heading", { name: "Improve Text" });
  return user;
}

it("cuts a text at its mistakes, and leaves out a place that cannot be", () => {
  const issue = (from: number, length: number) => ({ kind: "spelling" as const, from, length, suggestions: [], note: null });
  expect(pieces("a bad word", [issue(2, 3)])).toEqual([
    { text: "a ", issue: null },
    { text: "bad", issue: 0 },
    { text: " word", issue: null },
  ]);
  expect(pieces("short", [issue(3, 9)])).toEqual([{ text: "short", issue: null }]);
  expect(countText([issue(0, 1), { ...issue(2, 1), kind: "grammar" }])).toMatch(/^1 spelling mistake and 1 grammar mistake\./);
});

it("shows the selected text with its mistakes, and fixes one from its menu", async () => {
  const user = await show();
  expect(await screen.findByText(/1 spelling mistake and 1 grammar mistake/)).toBeVisible();
  expect(button("Insert")).toBeDisabled();
  await user.click(button("Spelling: Plese"));
  await user.click(await screen.findByRole("menuitem", { name: "Please" }));
  await waitFor(() => expect(rewriteCard.text).toBe("Please send the report to the hole team."));
  expect(await screen.findByText(/^1 grammar mistake\./)).toBeVisible();
  await user.click(button("Insert"));
  await waitFor(() => expect(rewriteCard.inserted).toBe("Please send the report to the hole team."));
  expect(refused("rewrite")).toEqual([]);
});

it("adds a word to the person's own words, or dismisses it", async () => {
  const user = await show();
  await user.click(await screen.findByRole("button", { name: "Spelling: Plese" }));
  await user.click(await screen.findByRole("menuitem", { name: "Add to Dictionary" }));
  await waitFor(() => expect(backend.state.settings.typingCheck.words).toEqual(["Plese"]));
  await user.click(await screen.findByRole("button", { name: "Grammar: hole" }));
  expect(screen.queryByRole("menuitem", { name: "Add to Dictionary" })).toBeNull();
  await user.click(await screen.findByRole("menuitem", { name: "Dismiss" }));
  expect(await screen.findByText("No spelling or grammar mistakes found.")).toBeVisible();
});

it("writes a new version, again, in a language or as asked, and goes back", async () => {
  const user = await show();
  expect(await screen.findByText("On this Mac")).toBeVisible();
  await user.click(button("Rephrase"));
  expect(await screen.findByText("Could you share the report with the whole team?")).toBeVisible();
  await user.click(button("Regenerate"));
  await waitFor(() => expect(backend.called("rewrite_run")).toHaveLength(2));
  await user.click(button("Translate"));
  await waitFor(() => expect(backend.called("rewrite_run").at(-1)?.request).toMatchObject({ action: "translate", language: "English" }));
  await user.type(screen.getByRole("textbox", { name: "Say how to change it" }), "more formal{Enter}");
  expect(await screen.findByText("(more formal) Please send the report to the whole team.")).toBeVisible();
  await user.click(button("Original"));
  expect(await screen.findByText(/1 spelling mistake/)).toBeVisible();
  expect(button("Insert")).toBeDisabled();
});

it("copies, and says so when the text could not be put in place", async () => {
  const user = await show("default", () => {
    rewriteCard.insertAs = "copied";
  });
  await user.click(await screen.findByRole("button", { name: "Shorter" }));
  await screen.findByText("Please send everyone the report.");
  await user.click(button("Insert"));
  expect(await screen.findByText(/could not be put in place, so it is copied/)).toBeVisible();
  await user.click(button("Copy"));
  expect(await screen.findByText("Copied.")).toBeVisible();
  expect(rewriteCard.copied).toBe("Please send everyone the report.");
});

it("says who writes online, and that an inserted text is remembered", async () => {
  const user = await show("default", () => {
    const { settings } = backend.state;
    backend.state.settings = {
      ...settings,
      online: { ...settings.online, connected: ["codex"], assistant: { app: "codex", id: "m", name: "Large Model" }, rewrites: true },
      writingMemory: { ...settings.writingMemory, on: true },
    };
  });
  expect(await screen.findByText("Online · Large Model")).toBeVisible();
  await user.click(button("Fix Grammar"));
  expect(await screen.findByText(/added to your writing memory/)).toBeVisible();
});

it("offers no new version without a model, but still the mistakes", async () => {
  await show("no-model");
  expect(await screen.findByText(/No model writes new versions yet/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Rephrase" })).toBeNull();
  expect(screen.getByRole("button", { name: "Spelling: Plese" })).toBeVisible();
});

it("says so when nothing is selected, shows the next selection, and closes with Escape", async () => {
  const user = await show("default", () => {
    rewriteCard.selected = null;
  });
  expect(await screen.findByRole("alert")).toHaveTextContent("No text is selected.");
  expect(screen.queryByRole("button", { name: "Insert" })).toBeNull();
  rewriteCard.selected = rewriteCard.text;
  rewriteCard.id = 2;
  await act(async () => bus.emit("rewrite-card"));
  expect(await screen.findByRole("button", { name: "Insert" })).toBeVisible();
  await user.keyboard("{Escape}");
  await waitFor(() => expect(backend.called("rewrite_close")).toHaveLength(1));
});
