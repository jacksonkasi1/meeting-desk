import { History } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Popover } from "@/components/ui/popover";
import { useAction } from "@/hooks/use-action";
import { notifyDone } from "@/stores/brief";
import { ROUND } from "./round";

export interface EarlierText {
  id: number;
  opening: string;
  /** Such as when it was saved. */
  about: ReactNode;
}

interface VersionsButtonProps {
  /** "Earlier summaries" */
  label: string;
  /** Null until they are known. */
  versions: EarlierText[] | null;
  /** Instead of the list, when there is nothing in it. */
  none?: string;
  onOpen?: () => void;
  onRestore: (id: number) => Promise<unknown>;
}

/** Earlier states of a text, each of which can be brought back. */
export function VersionsButton({ label, versions, none, onOpen, onRestore }: VersionsButtonProps) {
  const [open, setOpen] = useState(false);
  const { busy, run } = useAction();
  const change = (next: boolean) => {
    if (next) onOpen?.();
    setOpen(next);
  };
  const restore = async (id: number) => {
    await run(async () => {
      await onRestore(id);
      notifyDone("Brought back");
    });
    setOpen(false);
  };
  return (
    <Popover
      label={label}
      open={open}
      onOpenChange={change}
      align="end"
      className="w-80 p-2"
      trigger={
        <IconButton label={label} className={ROUND}>
          <History />
        </IconButton>
      }
    >
      <h3 className="px-2 pt-1 pb-2 text-label font-medium">{label}</h3>
      {versions?.length === 0 && none && <p className="px-2 pb-2 text-label text-muted">{none}</p>}
      <ul className="max-h-list space-y-1 overflow-y-auto">
        {versions?.map(({ id, opening, about }) => (
          <li key={id} className="flex items-center gap-2 rounded-control px-2 py-1.5 hover:bg-hover">
            <div className="min-w-0 flex-1">
              <p className="truncate text-label">{opening || "Empty"}</p>
              <p className="text-caption text-muted">{about}</p>
            </div>
            <Button size="sm" disabled={busy} onClick={() => void restore(id)}>
              Bring back
            </Button>
          </li>
        ))}
      </ul>
    </Popover>
  );
}
