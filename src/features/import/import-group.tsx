import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { plural } from "@/lib/format";
import { GroupActions } from "./group-actions";
import { ImportOptions } from "./import-options";
import { ImportRow } from "./import-row";
import { type ImportGroupState, useImportGroup } from "./use-import-group";

/** Rows shown before a person asks for the rest. */
const FEW = 4;

function heading({ active, working, failed, paused }: ImportGroupState): string {
  if (active) return `Adding ${plural(working.length, "file")}`;
  if (paused > 0) return `${plural(paused, "file")} not added`;
  return `${plural(failed, "file")} couldn't be added`;
}

/** The files on their way, above the meetings they become. */
export function ImportGroup() {
  const group = useImportGroup();
  const [all, setAll] = useState(false);
  const { rows, working, active } = group;
  if (rows.length === 0) return null;
  const title = heading(group);
  const done = working.filter(({ file }) => file.state === "done").length;
  const progress = working.reduce((sum, { stage }) => sum + stage.done, 0) / working.length;
  // One hidden row would only be replaced by a line of the same height.
  const many = rows.length > FEW + 1;
  const shown = many && !all ? rows.slice(0, FEW) : rows;
  return (
    <section aria-label="Files being added" className="mb-6">
      <div className="flex min-h-8 items-center gap-3">
        <h2 className="font-medium">{title}</h2>
        {active && done > 0 && (
          <span className="text-caption text-muted tabular-nums">
            {done} of {working.length} done
          </span>
        )}
        <GroupActions group={group} />
      </div>
      {active && <Progress label={title} value={progress} className="mt-1.5" />}
      <ul className="mt-2">
        {shown.map(({ file, stage }) => (
          <ImportRow key={file.path} file={file} stage={stage} />
        ))}
      </ul>
      {many && (
        <Button variant="link" aria-expanded={all} onClick={() => setAll(!all)} className="h-8 text-label">
          {all ? "Show fewer" : `and ${rows.length - FEW} more`}
        </Button>
      )}
      {group.held + group.failed > 0 && <ImportOptions />}
    </section>
  );
}
