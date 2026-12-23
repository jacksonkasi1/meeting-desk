import { CircleCheck } from "lucide-react";
import { BackToMeetings } from "@/components/back-to-meetings";
import { EmptyState } from "@/components/empty-state";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Disclosure } from "@/components/ui/disclosure";
import { ErrorNote } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useJobs } from "@/stores/jobs";
import type { Job } from "@/types";
import { JobRow } from "./job-row";
import { sortJobs } from "./sort-jobs";

export function QueueScreen() {
  const { jobs, error, load } = useJobs();
  const { open, stopped, done } = sortJobs(jobs ?? []);
  return (
    <Page title="In progress" back={<BackToMeetings />}>
      {error && (
        <ErrorNote
          error={error}
          className="mb-4"
          action={<Button size="sm" onClick={() => void load()}>Try again</Button>}
        />
      )}
      <div onKeyDown={onArrowKeys}>
        {jobs && open.length + stopped.length === 0 && (
          <div className="mb-12">
            <EmptyState icon={CircleCheck} title="Nothing in progress">
              Meetings appear here while they are being transcribed.
            </EmptyState>
          </div>
        )}
        {open.length > 0 && (
          <RowGroup>
            <JobList jobs={open} />
          </RowGroup>
        )}
        {stopped.length > 0 && (
          <RowGroup title="Stopped">
            <JobList jobs={stopped} />
          </RowGroup>
        )}
        {done.length > 0 && (
          <Disclosure label="Finished">
            <JobList jobs={done} />
          </Disclosure>
        )}
      </div>
    </Page>
  );
}

function JobList({ jobs }: { jobs: Job[] }) {
  return (
    <ul className="divide-y divide-line">
      {jobs.map((job) => (
        <JobRow key={job.id} job={job} />
      ))}
    </ul>
  );
}
