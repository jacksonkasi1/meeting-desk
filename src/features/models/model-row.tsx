import { ChevronDown } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/cn";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { ModelAction } from "./model-action";
import { ModelDetails } from "./model-details";
import { fit, FIT_LABEL, isInUse } from "./model-facts";
import { ModelMenu } from "./model-menu";
import { ModelProgress } from "./model-progress";
import { ProviderIcon } from "./provider-icon";
import { ModelSize, Ratings } from "./ratings";

export interface ModelRowProps {
  model: ModelInfo;
  /** The highlighted top model (active, or recommended when none is installed). */
  main?: boolean;
  recommended: boolean;
  blocked: boolean;
  open: boolean;
  onToggle: () => void;
}

/** One model: its mark, name and what sets it apart, then size, the one action, and the rest in a menu. */
export function ModelRow({ model, main, recommended, blocked, open, onToggle }: ModelRowProps) {
  const { descriptor, unverified } = model;
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const fits = macBytes ? fit(descriptor, macBytes) : "well";
  const active = isInUse(model);
  const nameId = useId();
  const detailsId = useId();
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (open) row.current?.scrollIntoView({ block: "nearest" });
  }, [open]);

  return (
    <li ref={row} className="py-3">
      <div className="group relative flex flex-wrap items-center gap-x-3 gap-y-2">
        <ProviderIcon descriptor={descriptor} unverified={unverified} />
        <div className="min-w-0 flex-1 basis-48">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="min-w-0 text-body font-medium break-words">
              <button
                id={nameId}
                type="button"
                data-nav-item
                aria-expanded={open}
                aria-controls={open ? detailsId : undefined}
                onClick={onToggle}
                className="cursor-pointer rounded-control text-left after:absolute after:inset-0 focus-visible:outline-none focus-visible:after:outline-2 focus-visible:after:-outline-offset-2 focus-visible:after:outline-focus"
              >
                {descriptor.name}
              </button>
            </h3>
            {descriptor.maker && (
              // Where room is short the mark beside the name says it, and the details do.
              <span className="hidden text-caption text-muted @2xl:inline">{descriptor.maker}</span>
            )}
            {recommended && <Badge tone="accent">Recommended</Badge>}
            {fits !== "well" && <Badge tone="warn">{fits === "no" ? "Too large" : "Heavy"}</Badge>}
          </div>
          <div className="mt-0.5">
            <Ratings model={descriptor} />
          </div>
          {fits !== "well" && (
            <p className="sr-only">{FIT_LABEL[fits]}</p>
          )}
        </div>
        <div className="relative z-10 flex shrink-0 items-center gap-1">
          <ModelSize model={descriptor} className="text-right @2xl:w-14" />
          {/* As wide as the widest button, so that sizes and buttons stand under each other. */}
          <div className="flex justify-end @2xl:min-w-26">
            <ModelAction
              model={model}
              blocked={blocked}
              describedBy={nameId}
              variant={main && !active ? "primary" : "secondary"}
            />
          </div>
          <ModelMenu model={model} />
          <button
            type="button"
            tabIndex={-1}
            aria-hidden
            onClick={onToggle}
            className="flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-control text-muted transition-colors hover:bg-hover hover:text-ink group-hover:text-ink"
          >
            <ChevronDown
              className={cn(
                "size-4 transition-transform duration-150",
                open && "rotate-180",
              )}
            />
          </button>
        </div>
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
