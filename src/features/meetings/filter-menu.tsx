import { ListFilter, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Menu, MenuChoice, MenuSeparator } from "@/components/ui/menu";
import { cn } from "@/lib/cn";
import { activeLabels, DATE_OPTIONS, STATUS_OPTIONS, useFilters } from "./filters";

/** The date and status filters behind one button that says what is set. */
export function FilterMenu() {
  const { date, status, set } = useFilters();
  const active = activeLabels({ date, status });
  const on = active.length > 0;
  return (
    <>
      <Menu
        trigger={
          <Button
            variant="ghost"
            aria-label={on ? `Filter: ${active.join(", ")}` : "Filter"}
            className={cn(on && "bg-accent-soft text-accent-text hover:bg-accent-soft hover:text-accent-text")}
          >
            <ListFilter /> {on ? active.join(", ") : "Filter"}
          </Button>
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
      {on && (
        <IconButton label="Reset filter" onClick={() => set({ date: "any", status: "any" })}>
          <X />
        </IconButton>
      )}
    </>
  );
}
