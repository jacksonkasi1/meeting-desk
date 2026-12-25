import { act, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { useOnline } from "@/stores/online";
import { button, openPanel, pane } from "./assistant-helpers";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { renderApp } from "./render-app";
import type { Scenario } from "./mock/state";

const ASTRA = { app: "codex", id: "gpt-6.3-astra", name: "GPT-6.3-Astra" } as const;
const CAPTION = "Answers come from Codex, online.";
const online = () => backend.state.settings.online;
const modelChip = () => screen.getByRole("button", { name: /^Model: / });

const connect = (assistant: typeof ASTRA | null = ASTRA) => {
  const online = { ...backend.state.settings.online, connected: ["codex" as const], assistant, summaries: false };
  backend.state.settings = { ...backend.state.settings, online };
  act(() => bus.emit("settings-changed"));
};

async function openMenu(user: Awaited<ReturnType<typeof openPanel>>) {
  await user.click(modelChip());
  return within(await screen.findByRole("dialog", { name: "Model that answers" }));
}

async function openWithout(scenario: Scenario) {
  const user = await renderApp(scenario);
  await user.keyboard("{Meta>}j{/Meta}");
  await screen.findByRole("complementary", { name: "Assistant" });
  return user;
}

beforeEach(() => useOnline.setState({ apps: null, checking: false, error: null }));

it("offers the models of this Mac, and asks no app before one is connected", async () => {
  const user = await openPanel("assistant-empty");
  expect(modelChip()).toHaveAccessibleName("Model: Gemma 4 12B, on this Mac");
  const menu = await openMenu(user);
  expect(menu.getByRole("button", { name: "Gemma 4 12B" })).toHaveAttribute("aria-pressed", "true");
  expect(menu.queryByRole("region", { name: /online/ })).toBeNull();
  await user.click(menu.getByRole("button", { name: "Ministral 8B" }));
  await waitFor(() => expect(modelChip()).toHaveAccessibleName("Model: Ministral 8B, on this Mac"));
  expect(backend.called("online_apps")).toEqual([]);
  expect(backend.called("choose_online_model")).toEqual([]);
});

it("changes to an online model and back", async () => {
  const user = await openPanel("assistant-empty");
  connect(null);
  expect(screen.queryByText(CAPTION)).toBeNull();
  let menu = await openMenu(user);
  const codex = within(await menu.findByRole("region", { name: "Codex, online" }));
  await user.click(await codex.findByRole("button", { name: ASTRA.name }));
  await waitFor(() => expect(modelChip()).toHaveAccessibleName("Model: GPT-6.3-Astra, online"));
  expect(online().assistant).toEqual(ASTRA);
  expect(pane().getByText(CAPTION)).toBeVisible();

  menu = await openMenu(user);
  expect(menu.getByRole("button", { name: "Gemma 4 12B" })).toHaveAttribute("aria-pressed", "false");
  await user.click(menu.getByRole("button", { name: "Ministral 8B" }));
  await waitFor(() => expect(modelChip()).toHaveAccessibleName("Model: Ministral 8B, on this Mac"));
  expect(backend.called("activate_model")).toEqual([{ id: "ministral-8b" }]);
  expect(online().assistant).toBeNull();
  expect(screen.queryByText(CAPTION)).toBeNull();
  // What the apps said once is kept.
  expect(backend.called("online_apps")).toHaveLength(1);
});

it("leads to the models", async () => {
  const user = await openPanel("assistant-empty");
  await user.click((await openMenu(user)).getByRole("button", { name: "Manage models…" }));
  expect(await screen.findByRole("region", { name: "Connect Codex or Antigravity" })).toBeVisible();
});

it("says why there is no answer while the internet is blocked", async () => {
  const user = await openPanel("assistant-empty");
  backend.state.settings.blockNetwork = true;
  connect();
  expect(await pane().findByText(/Internet access is blocked .* Codex can't answer/)).toBeVisible();
  const menu = await openMenu(user);
  expect(menu.getByRole("button", { name: ASTRA.name })).toBeDisabled();
  expect(backend.called("online_apps")).toEqual([]);
});

it("needs no model on this Mac once an online one is chosen", async () => {
  await openWithout("no-summary-model");
  expect(await pane().findByText(/or connect an online one/)).toBeVisible();
  expect(button("Open AI Models")).toBeVisible();
  connect();
  expect(await pane().findByRole("textbox", { name: "Ask the Assistant" })).toBeVisible();
  expect(pane().queryByRole("button", { name: "Open AI Models" })).toBeNull();
});

it("leads from the menu to connecting an app, in Settings", async () => {
  const user = await openPanel("assistant-empty");
  await user.click((await openMenu(user)).getByRole("button", { name: "Connect Codex or Antigravity…" }));
  const group = within(await screen.findByRole("region", { name: "Connect Codex or Antigravity" }));
  expect(await group.findByRole("button", { name: "Connect", description: "Codex" })).toBeEnabled();
  expect(screen.getByRole("tab", { name: "AI apps" })).toHaveAttribute("aria-selected", "true");
});
