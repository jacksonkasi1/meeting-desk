import { Check, ChevronsUpDown, Search } from "lucide-react";
import { type KeyboardEvent, useId, useState } from "react";
import { FIELD } from "@/components/ui/input";
import { Popover } from "@/components/ui/popover";
import type { Option } from "@/components/ui/select";
import { cn } from "@/lib/cn";

interface ListboxPopoverProps {
  id?: string;
  label: string;
  /** What the closed control shows. */
  summary: string;
  options: Option<string>[];
  selected: string[];
  multiple?: boolean;
  /** Draws a divider after this many options while the filter is empty. */
  pinned?: number;
  onToggle: (value: string) => void;
  className?: string;
}

/** A select with a filter, for lists too long for a plain menu. */
export function ListboxPopover(props: ListboxPopoverProps) {
  const { id, label, summary, className } = props;
  const [open, setOpen] = useState(false);
  return (
    <Popover
      label={label}
      open={open}
      onOpenChange={setOpen}
      className="flex max-h-list min-w-(--radix-popover-trigger-width) w-60 flex-col rounded-control"
      trigger={
        <button
          type="button"
          id={id}
          aria-label={`${label}: ${summary}`}
          className={cn(FIELD, "flex h-8 items-center justify-between gap-2 px-2.5 text-label", className)}
        >
          <span className="truncate">{summary}</span>
          <ChevronsUpDown aria-hidden className="size-3.5 shrink-0 text-muted" />
        </button>
      }
    >
      <FilterList {...props} onDone={() => setOpen(false)} />
    </Popover>
  );
}

function FilterList(props: ListboxPopoverProps & { onDone: () => void }) {
  const { label, options, selected, multiple, pinned = 0, onToggle, onDone } = props;
  const listId = useId();
  const [filter, setFilter] = useState("");
  const [active, setActive] = useState(0);
  const wanted = filter.trim().toLowerCase();
  const shown = options.filter((option) => option.label.toLowerCase().includes(wanted));

  const choose = (index: number) => {
    const option = shown[index];
    if (!option) return;
    onToggle(option.value);
    if (!multiple) onDone();
  };

  const move = (index: number) => {
    const next = Math.min(shown.length - 1, Math.max(0, index));
    setActive(next);
    document.getElementById(`${listId}-${next}`)?.scrollIntoView({ block: "nearest" });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown") move(active + 1);
    else if (event.key === "ArrowUp") move(active - 1);
    else if (event.key === "Enter") choose(active);
    else return;
    event.preventDefault();
  };

  return (
    <>
      <div className="flex items-center gap-2 border-b border-line px-3">
        <Search aria-hidden className="size-4 shrink-0 text-muted" />
        <input
          role="combobox"
          aria-label={`Filter ${label.toLowerCase()}`}
          aria-expanded
          aria-controls={listId}
          aria-activedescendant={shown.length ? `${listId}-${active}` : undefined}
          placeholder="Search"
          value={filter}
          onChange={(event) => {
            setFilter(event.target.value);
            setActive(0);
          }}
          onKeyDown={onKeyDown}
          className="h-9 w-full bg-transparent outline-none placeholder:text-muted"
        />
      </div>
      <div
        id={listId}
        role="listbox"
        aria-label={label}
        aria-multiselectable={multiple}
        className="min-h-0 flex-1 overflow-y-auto p-1"
      >
        {shown.map((option, index) => (
          <div
            key={option.value}
            id={`${listId}-${index}`}
            role="option"
            aria-selected={selected.includes(option.value)}
            onPointerMove={() => setActive(index)}
            onClick={() => choose(index)}
            className={cn(
              "flex h-7 items-center justify-between rounded-control px-2.5 text-label",
              index === active && "bg-hover",
              !wanted && pinned > 0 && index === pinned && "relative mt-2 before:absolute before:inset-x-1.5 before:-top-1 before:h-px before:bg-line",
            )}
          >
            {option.label}
            {selected.includes(option.value) && (
              <Check aria-hidden className="size-4 text-accent-text" />
            )}
          </div>
        ))}
        {shown.length === 0 && <p className="px-2.5 py-2 text-muted">No match</p>}
      </div>
    </>
  );
}
