import { ImageOff, X } from "lucide-react";
import { type CSSProperties, useEffect, useState } from "react";
import { Dialog } from "@/components/ui/dialog";
import { IconButton } from "@/components/ui/icon-button";
import type { Picture } from "@/lib/note-blocks";
import { api } from "@/services/api";

/** Its own size, unless it is taller than the token allows. */
const fitted = ({ width, height }: Picture, tallest: string): CSSProperties => ({
  aspectRatio: width / height,
  width: `min(${width}px, var(${tallest}) * ${width / height})`,
});

interface PictureBlockProps {
  meetingId: string;
  /** Null while it is being added. */
  picture: Picture | null;
  label: string;
  onRemove: () => void;
}

export function PictureBlock({ meetingId, picture, label, onRemove }: PictureBlockProps) {
  const { url, broken, fail } = usePicture(meetingId, picture?.id);
  const [large, setLarge] = useState(false);
  if (broken) {
    return (
      <Frame label={label} onRemove={onRemove}>
        <p className="flex items-center gap-2 rounded-card bg-subtle py-3 pr-12 pl-4 text-label text-muted">
          <ImageOff aria-hidden className="size-4 shrink-0" /> This picture can't be shown.
        </p>
      </Frame>
    );
  }
  if (!picture) {
    return (
      <p role="status" className="my-3 w-fit rounded-card bg-subtle px-4 py-3 text-label text-muted">
        Adding picture…
      </p>
    );
  }
  return (
    <Frame label={label} onRemove={onRemove}>
      <button
        type="button"
        aria-label={`Show ${label.toLowerCase()} larger`}
        onClick={() => setLarge(true)}
        // Its room is known before it is loaded, so nothing jumps.
        style={fitted(picture, "--picture-height")}
        className="block max-w-full cursor-zoom-in overflow-hidden rounded-card bg-subtle"
      >
        {url && <img src={url} alt="" onError={fail} className="size-full object-contain" />}
      </button>
      {large && url && (
        <Dialog open onOpenChange={setLarge} title={label} className="w-max max-w-dialog-fit">
          <img
            src={url}
            alt={label}
            style={fitted(picture, "--picture-height-large")}
            className="mx-auto max-w-full rounded-card"
          />
        </Dialog>
      )}
    </Frame>
  );
}

function Frame({ label, onRemove, children }: Pick<PictureBlockProps, "label" | "onRemove"> & { children: React.ReactNode }) {
  return (
    <div className="group relative my-3 w-fit max-w-full">
      {children}
      <IconButton
        label={`Remove ${label.toLowerCase()}`}
        variant="secondary"
        onClick={onRemove}
        className="absolute top-2 right-2 size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 [&_svg]:size-4"
      >
        <X />
      </IconButton>
    </div>
  );
}

function usePicture(meetingId: string, id: string | undefined) {
  const [url, setUrl] = useState<string>();
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    if (!id) return;
    let wanted = true;
    api.notePicture(meetingId, id).then(
      (found) => wanted && setUrl(found),
      () => wanted && setBroken(true),
    );
    return () => {
      wanted = false;
    };
  }, [meetingId, id]);
  return { url, broken, fail: () => setBroken(true) };
}
