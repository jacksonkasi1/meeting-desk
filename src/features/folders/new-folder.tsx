import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { FIELD } from "@/components/ui/input";
import { ErrorNote } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import { api, toAppError } from "@/services/api";
import type { AppError, Folder, Meeting } from "@/types";
import { FolderGlyph } from "./folder-glyph";
import { LookFields } from "./look-fields";
import { moveMeetings } from "./move-meetings";

interface NewFolderProps {
  /** What goes in it straight away. */
  meetings?: Pick<Meeting, "id" | "folderId">[];
  onMade?: () => void;
  onClose: () => void;
}

const PLAIN: Pick<Folder, "icon" | "color"> = { icon: "folder", color: "gray" };

/** Asks for the name of a folder, with its picture in the same field, and how it looks. */
export function NewFolder({ meetings = [], onMade, onClose }: NewFolderProps) {
  const [name, setName] = useState("");
  const [look, setLook] = useState(PLAIN);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const ready = name.trim() !== "" && !busy;
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!ready) return;
    setBusy(true);
    try {
      const folder = await api.createFolder(name.trim());
      if (look.icon !== PLAIN.icon || look.color !== PLAIN.color) await api.setFolderLook(folder.id, look.icon, look.color);
      await moveMeetings(meetings, folder.id);
      onMade?.();
      onClose();
    } catch (cause) {
      setError(toAppError(cause));
      setBusy(false);
    }
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title="New folder" className="max-w-sm">
      <form onSubmit={(event) => void submit(event)}>
        <label className={cn(FIELD, "mb-5 flex h-9 items-center gap-2.5 px-3 focus-within:outline-2 focus-within:outline-focus")}>
          <FolderGlyph folder={look} className="size-4.5" />
          <input
            autoFocus
            aria-label="Name"
            placeholder="Folder name"
            value={name}
            onChange={(event) => setName(event.target.value)}
            className="h-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted"
          />
        </label>
        <LookFields look={look} onChange={setLook} />
        {error && <ErrorNote error={error} className="mt-4" />}
        <div className="flex flex-col gap-2 pt-6">
          <Button variant="primary" type="submit" disabled={!ready} className="w-full">
            Create Folder
          </Button>
          <Button onClick={onClose} className="w-full border border-line bg-transparent hover:bg-hover">
            Cancel
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
