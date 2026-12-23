import { NameDialog } from "@/components/name-dialog";
import { api } from "@/services/api";
import type { Folder } from "@/types";

interface NewFolderProps {
  /** Runs before the dialog closes, such as to put a meeting in it. */
  onCreated?: (folder: Folder) => Promise<unknown>;
  onClose: () => void;
}

export function NewFolder({ onCreated, onClose }: NewFolderProps) {
  const create = async (name: string) => {
    const folder = await api.createFolder(name);
    await onCreated?.(folder);
  };
  return (
    <NameDialog
      title="New folder"
      label="Name"
      submitLabel="Create"
      onSubmit={create}
      onClose={onClose}
    />
  );
}
