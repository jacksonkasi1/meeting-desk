import { jobOf, useImports } from "@/stores/imports";
import { useJobs } from "@/stores/jobs";
import { stageOf } from "./stage";

/** The files on their way. Those that need a person or are being worked on come first. */
export function useImportGroup() {
  const { files, stopped } = useImports();
  const jobs = useJobs((s) => s.jobs);
  const all = files.map((file) => ({ file, stage: stageOf(file, jobOf(file, jobs), stopped) }));
  const rank = ({ file, stage }: (typeof all)[number]) =>
    file.state === "failed" ? 0 : stage.busy ? 1 : file.summary ? 3 : 2;
  const working = all.filter(
    ({ file }) => file.state !== "failed" && !(stopped && file.state === "waiting"),
  );
  return {
    rows: all.filter(({ file }) => file.state !== "done").sort((a, b) => rank(a) - rank(b)),
    /** Those being added, and those that have been. */
    working,
    active: working.some(({ file }) => file.state !== "done"),
    failed: files.filter((file) => file.state === "failed").length,
    held: all.filter(({ stage }) => stage.held).length,
    /** Files left out until a person continues. */
    paused: stopped ? files.filter((file) => file.state === "waiting").length : 0,
  };
}

export type ImportGroupState = ReturnType<typeof useImportGroup>;
