import { Note } from "@/components/ui/note";
import { Progress } from "@/components/ui/progress";
import { bytes, percent } from "@/lib/format";
import type { ModelInfo } from "@/types";

/** Work under way on the model's files, or why it failed. */
export function ModelProgress({ model: { descriptor, status } }: { model: ModelInfo }) {
  switch (status.kind) {
    case "verifying":
      return (
        <div role="status" className="mt-3">
          <p className="mb-2 text-label text-muted">Checking the files</p>
          <Progress label={`Checking ${descriptor.name}`} value={null} />
        </div>
      );
    case "downloading": {
      const { receivedBytes, totalBytes } = status;
      const fraction = totalBytes > 0 ? receivedBytes / totalBytes : null;
      return (
        <div className="mt-3">
          <p className="mb-2 text-label text-muted tabular-nums">
            Downloading {bytes(receivedBytes)}
            {fraction !== null && ` of ${bytes(totalBytes)} · ${percent(fraction)}`}
          </p>
          <Progress label={`Downloading ${descriptor.name}`} value={fraction} />
        </div>
      );
    }
    case "failed":
      return (
        <Note tone="warn" role="alert" className="mt-3">
          {status.message}
        </Note>
      );
    default:
      return null;
  }
}
