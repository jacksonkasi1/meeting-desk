import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, it } from "vitest";
import { App } from "@/app/app";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";
import { system } from "./setup";

const isDark = () => document.documentElement.classList.contains("dark");

it("follows macOS until a theme is chosen", async () => {
  const user = await renderApp();
  expect(isDark()).toBe(false);
  system.dark = true;
  act(() => system.listeners.forEach((listener) => listener()));
  expect(isDark()).toBe(true);

  await user.click(button("Settings"));
  await user.click(await screen.findByRole("combobox", { name: "Appearance" }));
  await user.click(await screen.findByRole("option", { name: "Light" }));
  await waitFor(() => expect(isDark()).toBe(false));
  expect(backend.state.settings.appearance).toBe("light");
});

it("keeps what was saved elsewhere since the page read its settings", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  const login = await screen.findByRole("switch", { name: "Open at login" });
  // A recording begun from the menu bar remembers its microphones; the page has not heard yet.
  const chosen = backend.state.settings.sources.map((source) => ({ ...source, deviceId: "desk-mic" }));
  expect(chosen).toHaveLength(1);
  backend.state.settings = { ...backend.state.settings, sources: chosen };
  await user.click(login);
  await waitFor(() => expect(backend.state.settings.startAtLogin).toBe(true));
  expect(backend.state.settings.sources).toEqual(chosen);
});

it("puts a setting back when it cannot be saved", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  backend.failNext("update_settings", { code: "internal", message: "Settings were not saved.", action: null });
  const login = await screen.findByRole("switch", { name: "Open at login" });
  await user.click(login);
  expect((await screen.findAllByText("Settings were not saved."))[0]).toBeVisible();
  expect(login).not.toBeChecked();
});

it("warns that memory-only recovery can lose a recording", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Privacy" }));
  await user.click(await screen.findByRole("button", { name: "Advanced" }));
  await user.click(await screen.findByRole("combobox", { name: "After a crash" }));
  await user.click(await screen.findByRole("option", { name: "Memory only" }));
  expect(await screen.findByText(/that recording is lost/)).toBeVisible();
});

it("confirms before old transcripts are deleted automatically", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Privacy" }));
  await user.click(await screen.findByRole("combobox", { name: "Delete transcripts" }));
  await user.click(await screen.findByRole("option", { name: "After 90 days" }));
  expect(backend.state.settings.transcriptRetentionDays).toBeNull();
  await user.click(button("Delete Old Transcripts"));
  await waitFor(() => expect(backend.state.settings.transcriptRetentionDays).toBe(90));
});

it("opens screens and dialogs with the keyboard", async () => {
  const user = await renderApp();
  await user.keyboard("{Meta>},{/Meta}");
  expect(await screen.findByRole("heading", { name: "Settings" })).toBeVisible();
  await user.keyboard("{Meta>}f{/Meta}");
  await waitFor(() => expect(screen.getByRole("searchbox")).toHaveFocus());
  await user.click(button("Help"));
  const dialog = await screen.findByRole("dialog", { name: "Help" });
  // The open dialog keeps the keyboard.
  await user.keyboard("{Meta>}oj{/Meta}");
  expect(backend.called("pick_audio_files")).toHaveLength(0);
  expect(screen.queryByRole("complementary", { name: "Assistant" })).toBeNull();
  for (let i = 0; i < 12; i += 1) {
    await user.tab();
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  }
  await user.keyboard("{Escape}{Meta>}n{/Meta}");
  expect(await screen.findByRole("timer")).toBeVisible();
});

it("moves through the meetings with the arrow keys", async () => {
  const user = await renderApp();
  (await screen.findByRole("button", { name: "Vendor onboarding review" })).focus();
  await user.keyboard("{ArrowDown}{ArrowDown}{ArrowUp}");
  expect(button("Quarterly risk committee")).toHaveFocus();
  await user.keyboard("{End}");
  expect(button("Room test")).toHaveFocus();
});

it("shows notices and follows the menu bar", async () => {
  await renderApp();
  act(() => bus.emit("notice", { code: "disk_full", message: "The disk is full.", action: "Free some space." }));
  expect((await screen.findAllByText("The disk is full."))[0]).toBeVisible();
  act(() => bus.emit("navigate", "record"));
  expect(await screen.findByRole("timer")).toBeVisible();
  act(() => bus.emit("navigate", "/queue"));
  expect(await screen.findByRole("heading", { name: "In progress" })).toBeVisible();
  act(() => bus.emit("navigate", "nowhere"));
  expect(screen.getByRole("heading", { name: "In progress" })).toBeVisible();
});

it("recovers when the app could not open its database", async () => {
  backend.reset("boot-error");
  const user = userEvent.setup();
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent("could not unlock its database");
  backend.state.scenario = "default";
  await user.click(button("Try again"));
  expect(await screen.findByRole("navigation")).toBeVisible();
});

const SCREENS: [string, Scenario, (string | RegExp)[]][] = [
  ["meetings", "default", []],
  ["meetings filter", "default", ["Filter"]],
  ["sidebar with icons only", "recording", ["Hide sidebar"]],
  ["no meetings", "empty", []],
  ["cannot record", "mic-denied", ["Start Recording"]],
  ["changing a recording", "recording", [/Board preparation/, /^Microphone and language/, "Advanced"]],
  ["no speaker model", "no-speaker-model", ["Weekly operations sync"]],
  ["files being added", "default", ["More ways to start", /^Import Audio…/, "Language and channels"]],
  ["recording", "warnings", [/Board preparation/]],
  ["live recording", "live-behind", [/Board preparation/]],
  ["transcript", "default", ["Vendor onboarding review"]],
  ["edit speakers", "default", ["Vendor onboarding review", "More actions", "Edit speakers"]],
  ["summary", "summary", ["Vendor onboarding review"]],
  ["summary being rewritten", "summary-rewriting", ["Vendor onboarding review"]],
  ["assistant", "assistant", ["Ask", "What was decided?", "3 sources"]],
  ["assistant beside a page", "assistant", ["Ask", "Show beside the page", "Conversations"]],
  ["meetings to ask about", "assistant-empty", ["Ask", /^Asking about/]],
  ["assistant without a model", "no-summary-model", ["Ask"]],
  ["answer that failed", "assistant-failed", ["Ask", "What was decided?"]],
  ["proposed titles and folders", "assistant-changes", ["Ask", "Change: library"]],
  ["several proposed changes", "assistant-changes", ["Ask", "Tidy this meeting"]],
  ["notes", "notes", ["Vendor onboarding review"]],
  ["notes beside a recording", "notes", [/Board preparation/]],
  ["queue", "default", [/^Transcribing/, "Finished"]],
  ["models", "offline", ["AI Models", "Parakeet v3", "Technical details"]],
  ["settings", "default", ["Settings"]],
  ["help", "default", ["Help", "Keyboard shortcuts"]],
];

// jsdom cannot measure contrast. Check that in a real browser when colours change.
const { elementFromPoint } = document;
afterEach(() => void Object.assign(document, { elementFromPoint }));

it.each(SCREENS)("has no accessibility violations: %s", async (_, scenario, clicks) => {
  const user = await renderApp(scenario);
  for (const name of clicks) {
    const item = screen.queryByRole("menuitem", { name });
    await user.click(item ?? (await screen.findByRole("button", { name })));
  }
  if (_ === "notes") await user.click(screen.getByRole("tab", { name: "My notes" }));
  await act(async () => new Promise((resolve) => setTimeout(resolve, 60)));
  // setup.ts gives the editor an answer of its own here, from which axe
  // concludes that no dialog is open.
  Reflect.deleteProperty(document, "elementFromPoint");
  const { violations } = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(" | ")}`)).toEqual([]);
});
