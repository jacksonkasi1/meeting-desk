import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
import type { AppError, Job } from "@/types";

interface JobsState {
  jobs: Job[] | null;
  error: AppError | null;
  load: () => Promise<void>;
}

const request = latestOnly();

export const useJobs = create<JobsState>((set) => ({
  jobs: null,
  error: null,
  load: async () => {
    const newest = request();
    try {
      const jobs = await api.listJobs();
      if (newest()) set({ jobs, error: null });
    } catch (cause) {
      if (newest()) set({ error: toAppError(cause) });
    }
  },
}));

/** The most recent job for a meeting. */
export const useMeetingJob = (meetingId: string): Job | null =>
  useJobs((s) => {
    let latest: Job | null = null;
    for (const job of s.jobs ?? []) {
      if (job.meetingId === meetingId && job.createdAtMs >= (latest?.createdAtMs ?? 0)) latest = job;
    }
    return latest;
  });
