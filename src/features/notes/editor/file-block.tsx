import { type ReactNodeViewProps, NodeViewWrapper } from "@tiptap/react";
import { Download, FileText, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { bytes as size } from "@/lib/format";
import { placeOf } from "@/services/notes-place";
import { attempt } from "@/stores/toasts";

/** An attached file: what it is, a way to get it back, and one to remove it. */
export function FileBlock({ node, selected, extension, deleteNode, editor }: ReactNodeViewProps) {
  const { id, name, bytes } = node.attrs as { id: string; name: string; bytes: number };
  const save = () => void attempt(() => placeOf(extension.options.textKey as string).saveFile(id));
  const remove = () => {
    deleteNode();
    editor.commands.focus();
  };
  return (
    <NodeViewWrapper
      role="group"
      aria-label={name}
      data-drag-handle
      className={cn(
        "my-2 flex h-10 w-fit max-w-full items-center gap-2 rounded-control bg-subtle pr-1 pl-3 text-label select-none",
        selected && "outline-2 outline-offset-2 outline-focus",
      )}
    >
      <FileText aria-hidden className="size-4 shrink-0 text-muted" />
      <span className="truncate font-medium">{name}</span>
      <span className="mr-1 shrink-0 text-caption text-muted">{size(bytes)}</span>
      <IconButton data-main label="Save a Copy" onClick={save} className="size-7 [&_svg]:size-4">
        <Download />
      </IconButton>
      {editor.isEditable && (
        <IconButton label={`Remove ${name}`} hint="Remove" onClick={remove} className="size-7 [&_svg]:size-4">
          <X />
        </IconButton>
      )}
    </NodeViewWrapper>
  );
}
