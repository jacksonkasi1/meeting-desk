import { ListFilter, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Menu, MenuChoice, MenuSeparator } from "@/components/ui/menu";
import { activeFilters, DATE_OPTIONS, STATUS_OPTIONS, useFilters } from "./filters";

/** The date and status filters behind one icon. `FilterChips` says what is set. */
export function FilterMenu() {
  const { date, status, set } = useFilters();
  const on = activeFilters({ date, status }).length > 0;
  return (
    <Menu
      trigger={
        <IconButton label="Filter" className={on ? "bg-accent-soft text-accent-text" : undefined}>
          <ListFilter />
        </IconButton>
      }
    >
      <MenuChoice
        label="Date"
        value={date}
        options={DATE_OPTIONS}
        onChange={(next) => set({ date: next })}
      />
      <MenuSeparator />
      <MenuChoice
        label="Status"
        value={status}
        options={STATUS_OPTIONS}
        onChange={(next) => set({ status: next })}
      />
    </Menu>
  );
}

/** Every filter that is set, each with its way off. Nothing otherwise. */
export function FilterChips() {
  const { date, status, set } = useFilters();
  const active = activeFilters({ date, status });
  if (active.length === 0) return null;
  return (
    <ul aria-label="Filters that are on" className="mb-3 flex flex-wrap gap-1.5">
      {active.map(({ label, clear }) => (
        <li key={label}>
          <button
            type="button"
            aria-label={`Remove filter: ${label}`}
            onClick={() => set(clear)}
            className="flex h-7 items-center gap-1.5 rounded-full bg-accent-soft pr-2 pl-3 text-label text-accent-text transition-opacity hover:opacity-80"
          >
            {label} <X aria-hidden className="size-3.5" />
          </button>
        </li>
      ))}
    </ul>
  );
}
