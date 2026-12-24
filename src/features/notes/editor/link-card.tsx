import { type Editor, useEditorState } from "@tiptap/react";
import { ExternalLink, Pencil, Unlink } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { Button } from "@/components/ui/button";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import { Floating } from "./floating";
import { linkAtCursor, removeLink } from "./use-link-editing";

export const openAddress = (href: string) => void attempt(() => api.openLink(href));

/** Where the link under the cursor leads, and what can be done with it. */
export function LinkCard({ editor, onEdit }: { editor: Editor; onEdit: () => void }) {
  const [closed, setClosed] = useState<number | null>(null);
  const link = useEditorState({
    editor,
    selector: ({ editor: { state, isFocused } }) => (isFocused && state.selection.empty ? linkAtCursor(editor) : null),
  });
  if (!link && closed !== null) setClosed(null);
  if (!link || link.from === closed) return null;
  const { href } = link;
  return (
    <Floating
      editor={editor}
      label="Link"
      at={link}
      onClose={() => setClosed(link.from)}
      className="flex max-w-80 items-center gap-0.5 p-1"
    >
      <Button size="sm" variant="ghost" onClick={() => openAddress(href)} className="min-w-0 shrink px-2">
        <ExternalLink />
        <span className="truncate">{href.replace(/^(https?:\/\/|mailto:)/, "")}</span>
      </Button>
      <IconButton label="Edit link" hint="Edit link ⌘K" onClick={onEdit}>
        <Pencil />
      </IconButton>
      <IconButton label="Remove link" onClick={() => removeLink(editor, link)}>
        <Unlink />
      </IconButton>
    </Floating>
  );
}
