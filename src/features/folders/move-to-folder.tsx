import { FolderPlus } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Popover } from "@/components/ui/popover";
import { ROW_ACTION } from "@/lib/row-styles";
import { cn } from "@/lib/cn";
import { useFolder, useFolders } from "@/stores/folders";
import type { Meeting } from "@/types";
import { FolderGlyph } from "./folder-glyph";
import { FolderPicker } from "./folder-picker";
import { moveMeetings } from "./move-meetings";
import { NewFolder } from "./new-folder";

interface ChooseFolderProps {
  meetings: Pick<Meeting, "id" | "folderId">[];
  label: string;
  trigger: ReactNode;
  align?: "start" | "end";
  onMoved?: () => void;
}

/** Opens the folders beside a button and puts the meetings in the chosen one. */
export function ChooseFolder({ meetings, label, trigger, align, onMoved }: ChooseFolderProps) {
  const folders = useFolders((s) => s.folders);
  const [open, setOpen] = useState(false);
  const [creating, setCreating] = useState(false);
  const [first] = meetings;
  const shared = first && meetings.every((m) => m.folderId === first.folderId) ? first.folderId : null;
  return (
    <>
      <Popover
        label={label}
        open={open}
        onOpenChange={setOpen}
        align={align}
        className="flex max-h-list w-60 flex-col overflow-hidden"
        trigger={trigger}
      >
        <FolderPicker
          folders={folders ?? []}
          currentId={shared}
          onSelect={(to) => {
            setOpen(false);
            void moveMeetings(meetings, to).then((moved) => moved && onMoved?.());
          }}
          onCreate={() => {
            setOpen(false);
            setCreating(true);
          }}
        />
      </Popover>
      {creating && <NewFolder meetings={meetings} onMade={onMoved} onClose={() => setCreating(false)} />}
    </>
  );
}

interface MoveToFolderProps {
  meeting: Pick<Meeting, "id" | "title" | "folderId">;
  /** The open folder, which its own rows need not name again. */
  openFolder?: string | null;
  /** In the header of a meeting, where it always shows. */
  alwaysShow?: boolean;
}

/** The folder a meeting is in, and the way to change it. */
export function MoveToFolder({ meeting, openFolder, alwaysShow }: MoveToFolderProps) {
  const { title, folderId } = meeting;
  const folder = useFolder(folderId);
  const named = folder && folderId !== openFolder;
  const label = folder ? `${title} is in ${folder.name}. Change folder` : `Add ${title} to a folder`;
  return (
    <ChooseFolder
      meetings={[meeting]}
      label={`Folders for ${title}`}
      align={alwaysShow ? "start" : "end"}
      trigger={
        named || alwaysShow ? (
          <Button
            variant="ghost"
            size="sm"
            aria-label={label}
            className={cn(
              "relative min-w-0 px-2 text-caption font-normal",
              alwaysShow ? "h-7.5 border border-line px-2.5" : "hidden @xl:inline-flex",
              alwaysShow && !named && "border-dashed border-field-line",
            )}
          >
            {named ? <FolderGlyph folder={folder} className="size-3.5!" /> : <FolderPlus className="size-3.5!" />}
            <span className={cn("max-w-28 truncate", alwaysShow && "sr-only @md:not-sr-only")}>{folder?.name ?? "Add to folder"}</span>
          </Button>
        ) : (
          <IconButton label={label} hint={folder ? "Change folder" : "Add to folder"} className={ROW_ACTION}>
            <FolderPlus />
          </IconButton>
        )
      }
    />
  );
}
