import { ChevronLeft } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { Folder } from "@/types";
import { FolderMenu } from "./folder-menu";

/** The name of the open folder, with the way back to the others. */
export function FolderHeading({ folder, onLeave }: { folder: Folder; onLeave: () => void }) {
  return (
    <div className="mb-4">
      <Button variant="ghost" size="sm" onClick={onLeave} className="-ml-2 gap-1 pr-3 pl-2">
        <ChevronLeft /> All folders
      </Button>
      <div className="mt-1 flex items-center justify-between gap-4 pr-1">
        <h2 className="min-w-0 truncate text-heading font-semibold">{folder.name}</h2>
        <FolderMenu folder={folder} onDeleted={onLeave} />
      </div>
    </div>
  );
}
