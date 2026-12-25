import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictationHistory } from "@/features/settings/dictation-history";
import { useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { backend } from "./mock/backend";
import { button } from "./render-app";

function Panel() {
  const { settings, update } = useSettings();
  return settings && <DictationHistory settings={settings} update={(patch) => void update(patch)} />;
}

const TWO = [
  { id: 2, createdAtMs: 2_000_000, app: "Mail", text: "See you on Friday.", spoken: "uh see you on friday" },
  { id: 1, createdAtMs: 1_000_000, app: null, text: "Buy milk", spoken: null },
];

async function open(on: boolean, dictations = TWO) {
  backend.state.settings.dictationHistory = on;
  backend.state.dictations = dictations;
  await useSettings.getState().load();
  render(<TooltipProvider><Panel /></TooltipProvider>);
  return userEvent.setup();
}
const toggle = () => screen.getByRole("switch", { name: "Keep what I dictate" });
const on = () => backend.state.settings.dictationHistory;

beforeEach(() => backend.reset());

it("is on for a new person, and leads to the page of the dictations", async () => {
  const user = await open(backend.state.settings.dictationHistory, []);
  expect(toggle()).toBeChecked();
  await user.click(button("Open"));
  expect(useNav.getState().route).toEqual({ name: "dictations" });
});

it("keeps nothing for a person who does not want that", async () => {
  const user = await open(false, []);
  expect(toggle()).not.toBeChecked();
  expect(screen.queryByRole("button", { name: "Open" })).toBeNull();
  await user.click(toggle());
  await waitFor(() => expect(on()).toBe(true));
  expect(await screen.findByRole("button", { name: "Open" })).toBeVisible();
});

it("asks what happens to the old ones when it is switched off", async () => {
  const user = await open(true);
  await user.click(toggle());
  await user.click(await screen.findByRole("button", { name: "Close" }));
  expect(on()).toBe(true);
  await user.click(toggle());
  await user.click(await screen.findByRole("button", { name: "Keep Them" }));
  await waitFor(() => expect(on()).toBe(false));
  expect(backend.state.dictations).toHaveLength(2);
  expect(button("Open")).toBeInTheDocument();

  await user.click(toggle());
  await waitFor(() => expect(on()).toBe(true));
  await user.click(toggle());
  await user.click(await screen.findByRole("button", { name: "Delete Them" }));
  await waitFor(() => expect(on()).toBe(false));
  expect(backend.state.dictations).toEqual([]);
});
