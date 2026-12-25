import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import type { LocalModels } from "@/types";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const HANDY = {
  id: "a1",
  name: "Whisper Large v3",
  app: "Handy",
  purpose: "speech_to_text" as const,
  bytes: 1_668_741_440,
  missing: null,
};
const VOICES = {
  id: "b2",
  name: "Nemotron 3 Speakers",
  app: "FluidVoice",
  purpose: "speaker_diarization" as const,
  bytes: 199_000_000,
  missing: null,
};

async function open(local: LocalModels, scenario?: Scenario) {
  const user = await renderApp(scenario);
  backend.state.local = local;
  await user.click(button("AI Models"));
  await screen.findByRole("heading", { name: "Whisper Large v3" });
  return user;
}
const section = () => screen.queryByRole("region", { name: "Already on this Mac" });
const region = () => screen.getByRole("region", { name: "Already on this Mac" });

it("shows what other apps downloaded, without being asked", async () => {
  await open({ models: [HANDY], unusableFrom: ["FluidVoice"] });
  const found = within(await screen.findByRole("region", { name: "Already on this Mac" }));
  expect(found.getByText("Downloaded by Handy · 1.7 GB")).toBeVisible();
  expect(found.getByText("Other models of FluidVoice work only in that app.")).toBeVisible();
});

const SEARCH = {
  id: "c3",
  name: "EmbeddingGemma 300M",
  app: "Notes",
  purpose: "search" as const,
  bytes: 333_590_944,
  missing: null,
};
const TITANET = {
  id: "d4",
  name: "TitaNet Large",
  app: "Notes",
  purpose: "speaker_diarization" as const,
  bytes: 101_405_493,
  missing: { modelId: "pyannote-segmentation-3.0-titanet-large", bytes: 5_992_913 },
};

it("shows each kind only in its own tab, which says that something was found", async () => {
  const user = await open({ models: [VOICES, SEARCH], unusableFrom: ["FluidVoice"] });
  const speakers = await screen.findByRole("tab", { name: "Speakers, 1 already on this Mac" });
  expect(screen.getByRole("tab", { name: "Speech" })).toBeVisible();
  expect(section()).toBeNull();

  await user.click(speakers);
  expect(within(region()).getByText("Nemotron 3 Speakers")).toBeVisible();
  expect(within(region()).queryByText("EmbeddingGemma 300M")).toBeNull();
  expect(within(region()).queryByText(/work only in that app/)).toBeNull();
});

it("uses a search model that was found", async () => {
  const user = await open({ models: [SEARCH], unusableFrom: [] }, "no-search-model");
  await user.click(await screen.findByRole("tab", { name: "Search, 1 already on this Mac" }));
  const found = within(region());
  expect(found.getByText("Downloaded by Notes · 334 MB")).toBeVisible();
  await user.click(found.getByRole("button", { name: "Use Model" }));
  expect(backend.called("use_local_model")).toEqual([{ id: "c3" }]);
  await waitFor(() => expect(section()).toBeNull());
  expect(screen.getByRole("tab", { name: "Search" })).toHaveAttribute("aria-selected", "true");
});

it("downloads only the part that is missing", async () => {
  const user = await open({ models: [TITANET], unusableFrom: [] });
  await user.click(await screen.findByRole("tab", { name: /^Speakers/ }));
  const found = within(region());
  expect(found.getByText("Downloaded by Notes · 101 MB · A small part is missing")).toBeVisible();
  const rest = () => found.getByRole("button", { name: "Download 6 MB" });
  await user.click(rest());
  expect(backend.called("download_model")).toEqual([{ id: TITANET.missing.modelId }]);
  expect(await screen.findByRole("progressbar", { name: "Downloading TitaNet Large" })).toBeVisible();
  expect(rest()).toBeDisabled();
});

it("uses one with a single click, and stops offering it", async () => {
  const user = await open({ models: [HANDY], unusableFrom: [] });
  const found = within(await screen.findByRole("region", { name: "Already on this Mac" }));
  await user.click(found.getByRole("button", { name: "Use Model" }));
  expect(backend.called("use_local_model")).toEqual([{ id: "a1" }]);
  expect(await screen.findByRole("heading", { name: "Whisper Large v3 (from Handy)" })).toBeVisible();
  await waitFor(() => expect(section()).toBeNull());
});

it("stays out of the way when there is nothing, and says so when asked", async () => {
  const user = await open({ models: [], unusableFrom: ["FluidVoice"] });
  expect(section()).toBeNull();
  await user.click(button("Scan This Mac"));
  expect(await screen.findByText(/^No new models\. Other models of FluidVoice/)).toBeVisible();
});

it("finds a model that arrived since", async () => {
  const user = await open({ models: [], unusableFrom: [] });
  backend.state.local = { models: [HANDY], unusableFrom: [] };
  await user.click(button("Scan This Mac"));
  await waitFor(() => expect(section()).toBeVisible());
  expect(screen.getByText("Found 1 model you can use")).toBeVisible();
});
