import { afterEach, expect, it, vi } from "vitest";
import { api } from "@/services/api";
import { useJobs } from "@/stores/jobs";
import { useModels } from "@/stores/models";
import type { Job, ModelInfo } from "@/types";

afterEach(() => {
  vi.restoreAllMocks();
  useModels.setState({ models: null });
  useJobs.setState({ jobs: null });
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
