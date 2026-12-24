import { Trash2 } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { ROUND } from "@/features/notes/tools/round";
import { deleteNote } from "@/stores/quick-notes";
import { QuickHistory } from "./history";

/** What a quick note has besides the tools of every text. */
export function NoteTools({ id }: { id: string }) {
  return (
    // In the narrowest page both would not fit. Delete is in the menu of the tab too.
    <div className="hidden items-center gap-1.5 @3xs:flex">
      <QuickHistory id={id} />
      <IconButton label="Delete note" onClick={() => void deleteNote(id)} className={ROUND}>
        <Trash2 />
      </IconButton>
    </div>
  );
}
