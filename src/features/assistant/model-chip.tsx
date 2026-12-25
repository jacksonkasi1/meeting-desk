import { ChevronDown } from "lucide-react";
import { useState } from "react";
import { OnlineAppIcon } from "@/components/online-app-icon";
import { Button } from "@/components/ui/button";
import { Popover } from "@/components/ui/popover";
import { useModels } from "@/stores/models";
import { useOnlineModel } from "@/stores/online";
import { ModelList } from "./model-list";

/** Says which model answers, and changes that. */
export function ModelChip() {
  const [open, setOpen] = useState(false);
  const online = useOnlineModel();
  const here = useModels((s) => s.models?.find((m) => m.descriptor.purpose === "summary" && m.active));
  const name = online?.name ?? here?.descriptor.name;
  if (!name) return null;
  return (
    <Popover
      label="Model that answers"
      open={open}
      onOpenChange={setOpen}
      className="max-h-list w-64 overflow-y-auto p-1"
      trigger={
        <Button
          variant="ghost"
          size="sm"
          aria-label={`Model: ${name}, ${online ? "online" : "on this Mac"}`}
          className="h-titlebar max-w-40 min-w-0 shrink gap-1 px-1.5 text-caption [&_svg]:size-3.5"
        >
          {online && <OnlineAppIcon app={online.app} className="size-3.5" />}
          <span className="truncate">{name}</span>
          <ChevronDown aria-hidden />
        </Button>
      }
    >
      <ModelList onDone={() => setOpen(false)} />
    </Popover>
  );
}
