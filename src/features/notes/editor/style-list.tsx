import { Check } from "lucide-react";
import { useEffect, useRef } from "react";
import { cn } from "@/lib/cn";
import type { BlockStyle } from "./block-styles";

interface StyleListProps<T extends BlockStyle> {
  label: string;
  styles: T[];
  /** The one the keyboard is on. */
  active: number;
  current?: T;
  onActive: (index: number) => void;
  onChoose: (style: T) => void;
}

/** Kinds of text with their icons and keys. The notes keep the keyboard. */
export function StyleList<T extends BlockStyle>({ label, styles, active, current, onActive, onChoose }: StyleListProps<T>) {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    list.current?.children[active]?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <div ref={list} role="listbox" aria-label={label} className="max-h-list w-56 overflow-y-auto p-1">
      {styles.map((style, index) => {
        const Icon = style.icon;
        return (
          <div
            key={style.label}
            role="option"
            aria-selected={current ? style === current : index === active}
            onPointerMove={() => onActive(index)}
            onClick={() => onChoose(style)}
            className={cn("flex h-8 items-center gap-2.5 rounded-control px-2.5", index === active && "bg-hover")}
          >
            <Icon aria-hidden className="size-4 shrink-0 text-muted" />
            <span className="flex-1">{style.label}</span>
            {style === current && <Check aria-hidden className="size-4 text-accent-text" />}
            {style.keys && <span aria-hidden className="text-caption text-muted">{style.keys}</span>}
          </div>
        );
      })}
    </div>
  );
}
