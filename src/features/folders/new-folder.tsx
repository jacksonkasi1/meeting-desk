import { NameDialog } from "@/components/name-dialog";
import { api } from "@/services/api";
import type { Meeting } from "@/types";
import { moveMeetings } from "./move-meetings";

interface NewFolderProps {
  /** What goes in it straight away. */
  meetings?: Pick<Meeting, "id" | "folderId">[];
  onMade?: () => void;
  onClose: () => void;
}

export function NewFolder({ meetings = [], onMade, onClose }: NewFolderProps) {
  const create = async (name: string) => {
    const folder = await api.createFolder(name);
    await moveMeetings(meetings, folder.id);
    onMade?.();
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
