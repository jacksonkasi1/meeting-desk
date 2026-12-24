import { type ReactNodeViewProps, NodeViewWrapper } from "@tiptap/react";
import { ImageOff, Maximize2, X } from "lucide-react";
import { type CSSProperties, useState } from "react";
import { Dialog } from "@/components/ui/dialog";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { useKeptPicture } from "./use-kept-picture";

/** Its own size, unless it is taller than the token allows. */
const fitted = (width: number, height: number, tallest: string): CSSProperties => ({
  aspectRatio: width / height,
  width: `min(${width}px, var(${tallest}) * ${width / height})`,
});

const TOOL = "size-7 bg-raised shadow-card [&_svg]:size-4";

/** A picture among the words: a click selects it, a double click shows it larger. */
export function PictureBlock({ node, selected, extension, deleteNode, editor }: ReactNodeViewProps) {
  const { id, width, height } = node.attrs as { id: string; width: number; height: number };
  const { url, broken, fail } = useKeptPicture(extension.options.textKey as string, id);
  const [large, setLarge] = useState(false);
  const remove = () => {
    deleteNode();
    editor.commands.focus();
  };
  return (
    <NodeViewWrapper
      role="group"
      aria-label="Picture"
      data-drag-handle
      className={cn(
        "group relative my-3 w-fit max-w-full rounded-card select-none",
        selected && "outline-2 outline-offset-2 outline-focus",
      )}
    >
      {broken ? (
        <p className="flex items-center gap-2 rounded-card bg-subtle py-3 pr-12 pl-4 text-label text-muted">
          <ImageOff aria-hidden className="size-4 shrink-0" /> This picture can't be shown.
        </p>
      ) : (
        <div
          onDoubleClick={() => setLarge(true)}
          // Its room is known before it is loaded, so nothing jumps.
          style={fitted(width, height, "--picture-height")}
          className="max-w-full overflow-hidden rounded-card bg-subtle"
        >
          {url && <img src={url} alt="" draggable={false} onError={fail} className="size-full object-contain animate-fade-in" />}
        </div>
      )}
      <div
        className={cn(
          "absolute top-2 right-2 flex gap-1 transition-opacity group-hover:opacity-100 focus-within:opacity-100",
          !selected && "opacity-0",
        )}
      >
        {!broken && (
          <IconButton data-main label="Show larger" onClick={() => setLarge(true)} className={TOOL}>
            <Maximize2 />
          </IconButton>
        )}
        {editor.isEditable && (
          <IconButton label="Remove picture" onClick={remove} className={TOOL}>
            <X />
          </IconButton>
        )}
      </div>
      {large && url && (
        <Dialog open onOpenChange={setLarge} title="Picture" className="w-max max-w-dialog-fit">
          <img
            src={url}
            alt="Picture"
            style={fitted(width, height, "--picture-height-large")}
            className="mx-auto max-w-full rounded-card"
          />
        </Dialog>
      )}
    </NodeViewWrapper>
  );
}
