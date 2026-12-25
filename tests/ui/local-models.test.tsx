import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import type { LocalModels } from "@/types";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const HANDY = {
  id: "a1",
  name: "Whisper Large v3",
  app: "Handy",
  purpose: "speech_to_text" as const,
  bytes: 1_668_741_440,
};
const VOICES = {
  id: "b2",
  name: "Nemotron 3 Speakers",
  app: "FluidVoice",
  purpose: "speaker_diarization" as const,
  bytes: 199_000_000,
};

async function open(local: LocalModels) {
  const user = await renderApp();
  backend.state.local = local;
  await user.click(button("AI Models"));
  await screen.findByRole("heading", { name: "Whisper Large v3" });
  return user;
}
const section = () => screen.queryByRole("region", { name: "Already on this Mac" });

it("shows what other apps downloaded, without being asked", async () => {
  await open({ models: [HANDY], others: [], unusableFrom: ["FluidVoice"] });
  const found = within(await screen.findByRole("region", { name: "Already on this Mac" }));
  expect(found.getByText("Downloaded by Handy · 1.7 GB")).toBeVisible();
  expect(found.getByText("Other models of FluidVoice work only in that app.")).toBeVisible();
});

it("says which one is for telling speakers apart", async () => {
  await open({ models: [HANDY, VOICES], others: [], unusableFrom: [] });
  expect(await screen.findByText("Tells speakers apart · Downloaded by FluidVoice · 199 MB")).toBeVisible();
});

it("names one it can't use and says why, without a button", async () => {
  const other = { name: "Parakeet TDT 0.6B v3", app: "Notes", bytes: 668_757_119, reason: "format" as const };
  await open({ models: [], others: [other], unusableFrom: [] });
  const found = within(await screen.findByRole("region", { name: "Already on this Mac" }));
  expect(found.getByText("Its file opens only in that app · Downloaded by Notes · 669 MB")).toBeVisible();
  expect(found.queryByRole("button")).toBeNull();
});

it("uses one with a single click, and stops offering it", async () => {
  const user = await open({ models: [HANDY], others: [], unusableFrom: [] });
  const found = within(await screen.findByRole("region", { name: "Already on this Mac" }));
  await user.click(found.getByRole("button", { name: "Use Model" }));
  expect(backend.called("use_local_model")).toEqual([{ id: "a1" }]);
  expect(await screen.findByRole("heading", { name: "Whisper Large v3 (from Handy)" })).toBeVisible();
  await waitFor(() => expect(section()).toBeNull());
});

it("stays out of the way when there is nothing, and says so when asked", async () => {
  const user = await open({ models: [], others: [], unusableFrom: ["FluidVoice"] });
  expect(section()).toBeNull();
  await user.click(button("Scan This Mac"));
  expect(await screen.findByText(/^No new models\. Other models of FluidVoice/)).toBeVisible();
});

it("finds a model that arrived since", async () => {
  const user = await open({ models: [], others: [], unusableFrom: [] });
  backend.state.local = { models: [HANDY], others: [], unusableFrom: [] };
  await user.click(button("Scan This Mac"));
  await waitFor(() => expect(section()).toBeVisible());
  expect(screen.getByText("Found 1 model you can use")).toBeVisible();
});
