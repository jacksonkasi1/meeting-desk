import { AudioLines, ChevronDown, Folder, Layers } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Popover } from "@/components/ui/popover";
import { useAssistant } from "@/stores/assistant";
import { scopeFor, useInView } from "@/stores/assistant-state";
import { useFolders } from "@/stores/folders";
import { useLibrary } from "@/stores/library";
import { useNav } from "@/stores/nav";
import { scopeLabel } from "./scope-label";
import { ScopeList } from "./scope-list";

const ICON = { all: Layers, folder: Folder, meetings: AudioLines };

/** Says which meetings are asked about, and changes that. */
export function ScopeChip() {
  const [open, setOpen] = useState(false);
  const seen = useInView();
  const scope = scopeFor(useAssistant((s) => s.scope), seen);
  const meetings = useLibrary((s) => s.meetings);
  const folders = useFolders((s) => s.folders);
  const beside = useNav((s) => s.route.name !== "assistant");
  const label = scopeLabel(scope, { seen, beside, meetings, folders });
  const Icon = ICON[scope.kind];
  return (
    <Popover
      label="Meetings to ask about"
      open={open}
      onOpenChange={setOpen}
      className="flex max-h-list w-72 flex-col"
      trigger={
        <Button
          variant="ghost"
          size="sm"
          aria-label={`Asking about: ${label}`}
          className="h-titlebar min-w-0 shrink gap-1.5 px-2 text-caption [&_svg]:size-3.5"
        >
          <Icon aria-hidden />
          <span className="truncate">{label}</span>
          <ChevronDown aria-hidden />
        </Button>
      }
    >
      <ScopeList scope={scope} seen={seen} onDone={() => setOpen(false)} />
    </Popover>
  );
}
