import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { go } from "@/stores/nav";
import type { SearchIndex } from "@/types";
import { indexState } from "./storage-kinds";

interface StorageSearchProps {
  index: SearchIndex;
  on: boolean;
  onChange: (on: boolean) => void;
}

/** Whether there is an index of meanings, and how far it is. */
export function StorageSearch({ index, on, onChange }: StorageSearchProps) {
  // The switch answers at once, the figures a moment later.
  const state = !on ? "Off" : index.state === "off" ? "" : indexState(index);
  return (
    <Row
      title="Search by meaning"
      description={
        <>
          <p>Helps the Assistant find what you mean, not only the words you type.</p>
          <p className="mt-1 flex flex-wrap items-center gap-x-2">
            <span role="status" className="font-medium text-ink tabular-nums">{state}</span>
            {on && index.state === "no_model" && (
              <Button variant="link" onClick={() => go({ name: "models", show: "search" })}>
                Open AI Models
              </Button>
            )}
          </p>
        </>
      }
    >
      <Switch label="Search by meaning" checked={on} onChange={onChange} />
    </Row>
  );
}
