import { Ellipsis, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { NameDialog } from "@/components/name-dialog";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { api } from "@/services/api";
import type { Folder } from "@/types";

interface FolderMenuProps {
  folder: Folder;
  onDeleted?: () => void;
}

export function FolderMenu({ folder: { id, name }, onDeleted }: FolderMenuProps) {
  const [asking, setAsking] = useState<"rename" | "delete" | null>(null);
  const close = () => setAsking(null);
  const remove = async () => {
    await api.deleteFolder(id);
    onDeleted?.();
  };
  return (
    <>
      <Menu
        trigger={
          <Button
            variant="ghost"
            aria-label={`More actions for folder ${name}`}
            className="relative size-8 px-0"
          >
            <Ellipsis />
          </Button>
        }
      >
        <MenuItem onSelect={() => setAsking("rename")}>
          <Pencil /> Rename…
        </MenuItem>
        <MenuSeparator />
        <MenuItem danger onSelect={() => setAsking("delete")}>
          <Trash2 /> Delete…
        </MenuItem>
      </Menu>
      {asking === "rename" && (
        <NameDialog
          title="Rename folder"
          label="Name"
          initial={name}
          submitLabel="Rename"
          onSubmit={(next) => api.renameFolder(id, next)}
          onClose={close}
        />
      )}
      {asking === "delete" && (
        <Confirm
          title={`Delete the folder “${name}”?`}
          confirmLabel="Delete Folder"
          onConfirm={remove}
          onClose={close}
        >
          <p>Its meetings are kept. You find them under All meetings.</p>
        </Confirm>
      )}
    </>
  );
}
