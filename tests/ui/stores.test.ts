import { afterEach, expect, it, vi } from "vitest";
import { api } from "@/services/api";
import { useJobs } from "@/stores/jobs";
import { useModels } from "@/stores/models";
import { useRecording } from "@/stores/recording";
import type { Job, ModelInfo } from "@/types";
import { makeRecording } from "./mock/state";

afterEach(() => {
  vi.restoreAllMocks();
  useModels.setState({ models: null });
  useJobs.setState({ jobs: null });
  useRecording.getState().apply(null);
});

/** Two requests whose answers arrive in the wrong order. */
function outOfOrder<T>(older: T, newer: T) {
  let answerOlder: (value: T) => void = () => undefined;
  const calls = [new Promise<T>((resolve) => (answerOlder = resolve)), Promise.resolve(newer)];
  return { next: () => calls.shift() as Promise<T>, late: () => answerOlder(older) };
}

it("keeps the newest list of models when an older answer arrives late", async () => {
  const newer: ModelInfo[] = [];
  const answers = outOfOrder<ModelInfo[]>([], newer);
  vi.spyOn(api, "listModels").mockImplementation(answers.next);
  const first = useModels.getState().load();
  await useModels.getState().load();
  answers.late();
  await first;
  expect(useModels.getState().models).toBe(newer);
});

it("keeps the newest list of work when an older answer arrives late", async () => {
  const newer: Job[] = [];
  const answers = outOfOrder<Job[]>([], newer);
  vi.spyOn(api, "listJobs").mockImplementation(answers.next);
  const first = useJobs.getState().load();
  await useJobs.getState().load();
  answers.late();
  await first;
  expect(useJobs.getState().jobs).toBe(newer);
});

it("keeps the steady part of a recording the same object while only time and loudness change", () => {
  const first = makeRecording("Planning", [{ deviceId: "builtin", separateChannels: false, participant: null }]);
  const { apply } = useRecording.getState();
  apply(first);
  const steady = useRecording.getState().steady;
  expect(steady).toMatchObject({ title: "Planning", phase: "recording", levels: [{ connected: true }] });

  const louder = first.levels.map((level) => ({ ...level, rmsDb: -12, peakDb: -6 }));
  apply({ ...first, elapsedMs: 100, blocksWritten: 3, levels: louder });
  expect(useRecording.getState().status?.elapsedMs).toBe(100);
  expect(useRecording.getState().steady).toBe(steady);

  apply({ ...first, elapsedMs: 200, phase: "paused" });
  expect(useRecording.getState().steady).not.toBe(steady);
  expect(useRecording.getState().steady?.phase).toBe("paused");

  apply({ ...first, elapsedMs: 300, levels: louder.map((level) => ({ ...level, connected: false })) });
  expect(useRecording.getState().steady?.levels[0]?.connected).toBe(false);

  apply(null);
  expect(useRecording.getState().steady).toBeNull();
});
