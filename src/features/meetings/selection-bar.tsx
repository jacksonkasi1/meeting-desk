import { Folder, Sparkles, Trash2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { ChooseFolder } from "@/features/folders/move-to-folder";
import { canDelete } from "@/lib/labels";
import { openAssistantWith } from "@/stores/assistant";
import type { Meeting } from "@/types";

interface SelectionBarProps {
  meetings: Meeting[];
  onDelete: () => void;
  onClear: () => void;
}

/** What can be done with the selected meetings. It floats at the end of the list. */
export function SelectionBar({ meetings, onDelete, onClear }: SelectionBarProps) {
  return (
    <div data-bottom-bar className="pointer-events-none sticky bottom-4 z-20 mt-4 flex justify-center">
      <div
        role="toolbar"
        aria-label="Selected meetings"
        className="pointer-events-auto flex animate-rise-in items-center gap-1 rounded-card bg-raised p-1.5 shadow-pop"
      >
        <p role="status" className="px-2 text-label font-medium whitespace-nowrap tabular-nums">
          {meetings.length} selected
        </p>
        <ChooseFolder
          meetings={meetings}
          label="Move to folder"
          onMoved={onClear}
          trigger={
            <Button variant="ghost" aria-label="Move to folder">
              <Folder /> <span className="hidden @xl:inline">Move to folder</span>
            </Button>
          }
        />
        <Button
          variant="ghost"
          aria-label="Ask Assistant"
          onClick={() => openAssistantWith(meetings.map((m) => m.id))}
        >
          <Sparkles /> <span className="hidden @xl:inline">Ask Assistant</span>
        </Button>
        <IconButton label="Delete" shortcut="Delete" disabled={!meetings.some(canDelete)} onClick={onDelete}>
          <Trash2 />
        </IconButton>
        <IconButton label="Clear selection" shortcut="Esc" onClick={onClear}>
          <X />
        </IconButton>
      </div>
    </div>
  );
}
