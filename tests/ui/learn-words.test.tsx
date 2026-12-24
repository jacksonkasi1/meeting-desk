import { waitFor } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { offerWord, textBefore } from "@/features/transcript/use-learn";
import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import { useToasts } from "@/stores/toasts";
import { backend } from "./mock/backend";

const toasts = () => useToasts.getState().toasts;

beforeEach(async () => {
  backend.reset();
  useToasts.setState({ toasts: [] });
  await useSettings.getState().load();
});

it("offers a corrected name once, and saves it only with Add", async () => {
  backend.state.corrected = { heard: "Kartik", write: "Karthik" };
  await offerWord("Ask Kartik", "Ask Karthik");
  expect(toasts().map((t) => t.message)).toEqual(["Always write “Karthik”?"]);
  expect(backend.state.settings.dictionary).toEqual([]);
  toasts()[0]?.button?.run();
  await waitFor(() => expect(backend.state.settings.dictionary).toEqual([{ heard: "Kartik", write: "Karthik" }]));
  useToasts.setState({ toasts: [] });
  await offerWord("Ask Kartik", "Ask Karthik");
  expect(toasts()).toEqual([]);
});

it("asks nothing about other changes, or when it is switched off", async () => {
  await offerWord("Good morning", "Good evening");
  await offerWord("Same", "Same");
  expect(toasts()).toEqual([]);
  const meeting = backend.state.meetings.find((m) => m.status === "ready")?.id ?? "";
  const segment = (await api.getTranscript(meeting)).segments[0];
  expect(segment?.text).toBeTruthy();
  expect(await textBefore(meeting, segment?.id ?? "")).toBe(segment?.text);
  await useSettings.getState().update({ learnWords: false });
  expect(await textBefore(meeting, segment?.id ?? "")).toBeNull();
});
