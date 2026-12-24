import { Confirm } from "@/components/ui/confirm";
import { api } from "@/services/api";
import type { Folder } from "@/types";
import { FolderLookDialog } from "./folder-look-dialog";

export type FolderQuestion = "rename" | "look" | "delete";
export type AskFolder = (question: FolderQuestion) => void;

interface FolderDialogsProps extends DeleteFolderProps {
  /** Renaming happens in place, where the name is. */
  asking: FolderQuestion | null;
}

/** The questions about a folder that open over the page. */
export function FolderDialogs({ asking, ...props }: FolderDialogsProps) {
  if (asking === "delete") return <DeleteFolder {...props} />;
  if (asking === "look") return <FolderLookDialog folder={props.folder} onClose={props.onClose} />;
  return null;
}

interface DeleteFolderProps {
  folder: Folder;
  onDeleted?: () => void;
  onClose: () => void;
}

function DeleteFolder({ folder: { id, name }, onDeleted, onClose }: DeleteFolderProps) {
  const remove = async () => {
    await api.deleteFolder(id);
    onDeleted?.();
  };
  return (
    <Confirm title={`Delete the folder “${name}”?`} confirmLabel="Delete Folder" onConfirm={remove} onClose={onClose}>
      <p>Its meetings are kept. You find them under Meetings.</p>
    </Confirm>
  );
}
