import { Confirm } from "@/components/ui/confirm";
import { api } from "@/services/api";
import type { Folder } from "@/types";

export type FolderQuestion = "rename" | "delete";
export type AskFolder = (question: FolderQuestion) => void;

interface DeleteFolderProps {
  folder: Folder;
  onDeleted?: () => void;
  onClose: () => void;
}

export function DeleteFolder({ folder: { id, name }, onDeleted, onClose }: DeleteFolderProps) {
  const remove = async () => {
    await api.deleteFolder(id);
    onDeleted?.();
  };
  return (
    <Confirm title={`Delete the folder “${name}”?`} confirmLabel="Delete Folder" onConfirm={remove} onClose={onClose}>
      <p>Its meetings are kept. You find them under All meetings.</p>
    </Confirm>
  );
}
