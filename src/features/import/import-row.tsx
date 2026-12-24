import { LoaderCircle, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { errorText } from "@/lib/error-text";
import { fileName } from "@/lib/format";
import { type ImportFile, removeFile } from "@/stores/imports";
import { go } from "@/stores/nav";
import { attempt } from "@/stores/toasts";
import type { Stage } from "./stage";

/** One file: its name, and quietly where it is. */
export function ImportRow({ file, stage }: { file: ImportFile; stage: Stage }) {
  const { path, meeting, error } = file;
  const name = fileName(path);
  return (
    <li className="flex min-h-8 items-center gap-3">
      <span className="min-w-0 flex-1">
        {meeting ? (
          <button
            type="button"
            onClick={() => go({ name: "transcript", id: meeting.id })}
            className="block max-w-full truncate rounded-control text-left hover:underline"
          >
            {name}
          </button>
        ) : (
          <span className="block truncate">{name}</span>
        )}
        {error && (
          <span role="alert" className="block pb-1 text-caption text-warn-text">
            {errorText(error)}
          </span>
        )}
      </span>
      {!error && (
        <span className="flex shrink-0 items-center gap-1.5 text-caption text-muted tabular-nums">
          {stage.busy && (
            <LoaderCircle aria-hidden className="size-3.5 animate-spin [animation-duration:2s]" />
          )}
          {stage.label}
        </span>
      )}
      {/* Kept in every row, so that the words line up. */}
      <span className="size-7 shrink-0">
        {(stage.held || error) && (
          <IconButton
            label={`Remove ${name}`}
            onClick={() => void attempt(() => removeFile(path))}
            className="size-7 [&_svg]:size-3.5"
          >
            <X />
          </IconButton>
        )}
      </span>
    </li>
  );
}
