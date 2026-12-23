import { useRef } from "react";
import { SearchInput } from "@/components/ui/search-input";
import { useSearchRequest } from "@/hooks/use-search-request";
import { FilterMenu } from "./filter-menu";
import { useFilters } from "./filters";

export function FilterBar() {
  const text = useFilters((s) => s.text);
  const set = useFilters((s) => s.set);
  const input = useRef<HTMLInputElement>(null);
  useSearchRequest(() => {
    input.current?.focus();
    input.current?.select();
  });

  return (
    <div className="mb-3 flex items-center gap-2">
      <SearchInput
        ref={input}
        label="Search meetings and transcripts"
        placeholder="Search your meetings"
        value={text}
        onChange={(next) => set({ text: next })}
        onKeyDown={(event) => event.key === "Escape" && set({ text: "" })}
        className="flex-1"
      />
      <FilterMenu />
    </div>
  );
}
