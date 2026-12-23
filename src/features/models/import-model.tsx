import { FolderInput } from "lucide-react";
import { Button } from "@/components/ui/button";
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
    <Button variant="ghost" disabled={busy} onClick={() => void run(add)}>
      <FolderInput /> Import Local Model
    </Button>
  );
}
