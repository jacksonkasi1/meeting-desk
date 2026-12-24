import { FolderInput } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { notify } from "@/stores/toasts";

/** Adds a model from a file, for a Mac without a connection. */
export function ImportModel({ onImported }: { onImported: (id: string) => void }) {
  const { busy, run } = useAction();
  const add = async () => {
    const imported = await api.importModel();
    if (!imported) return;
    notify(`${imported.descriptor.name} imported`);
    onImported(imported.descriptor.id);
  };
  return (
    <IconButton
      label="Import Local Model"
      hint="Add a model from a file"
      disabled={busy}
      onClick={() => void run(add)}
    >
      <FolderInput />
    </IconButton>
  );
}
