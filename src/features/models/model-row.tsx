import { ChevronDown } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/cn";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { ModelAction } from "./model-action";
import { ModelDetails } from "./model-details";
import { fit, FIT_LABEL, isSpeech, summaryOf } from "./model-facts";
import { ModelProgress } from "./model-progress";
import { RemoveModel } from "./remove-model";
import { Ratings } from "./ratings";

export interface ModelRowProps {
  model: ModelInfo;
  /** The model at the top of the screen, shown larger. */
  main?: boolean;
  recommended: boolean;
  blocked: boolean;
  open: boolean;
  onToggle: () => void;
}

/** A model in plain words. Clicking anywhere but its action opens the details. */
export function ModelRow({ model, main, recommended, blocked, open, onToggle }: ModelRowProps) {
  const { descriptor } = model;
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const fits = macBytes ? fit(descriptor, macBytes) : "well";
  const nameId = useId();
  const detailsId = useId();
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (open) row.current?.scrollIntoView({ block: "nearest" });
  }, [open]);

  return (
    <li ref={row} className={main ? "py-5" : "py-4"}>
      <div className="group relative">
        <div className="flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className={cn("min-w-0 font-medium break-words", main && "text-heading font-semibold")}>
                <button
                  id={nameId}
                  type="button"
                  data-nav-item
                  aria-expanded={open}
                  aria-controls={open ? detailsId : undefined}
                  onClick={onToggle}
                  className="rounded-control text-left after:absolute after:inset-0"
                >
                  {descriptor.name}
                </button>
              </h3>
              {recommended && <Badge tone="accent">Recommended for this Mac</Badge>}
            </div>
            <p className={cn("mt-0.5 text-muted", !main && "text-label")}>{summaryOf(model)}</p>
          </div>
          <div className="relative z-10 flex flex-wrap items-center justify-end gap-1">
            <ModelAction
              model={model}
              blocked={blocked}
              describedBy={nameId}
              variant={main ? "primary" : "secondary"}
            />
            <RemoveModel model={model} describedBy={nameId} />
          </div>
          <ChevronDown
            aria-hidden
            className={cn(
              "mt-2.5 size-4 shrink-0 text-muted transition-transform group-hover:text-ink",
              open && "rotate-180",
            )}
          />
        </div>
        {isSpeech(model) && (
          <div className="mt-3">
            <Ratings model={descriptor} />
          </div>
        )}
        {fits !== "well" && <p className="mt-2 text-label text-warn-text">{FIT_LABEL[fits]}</p>}
      </div>
      <ModelProgress model={model} />
      {open && (
        <div id={detailsId}>
          <ModelDetails model={model} />
        </div>
      )}
    </li>
  );
}
