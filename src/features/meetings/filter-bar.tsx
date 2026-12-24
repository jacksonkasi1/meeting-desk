import { PanelRight } from "lucide-react";
import { useRef } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { SearchInput } from "@/components/ui/search-input";
import { useSearchRequest } from "@/hooks/use-search-request";
import { FilterMenu } from "./filter-menu";
import { useFilters } from "./filters";
import { usePreview, useRoomForPreview } from "./use-preview";

/** Finding meetings, at the end of the line with the tabs. */
export function FilterBar() {
  const text = useFilters((s) => s.text);
  const set = useFilters((s) => s.set);
  const { hidden, toggle } = usePreview();
  const room = useRoomForPreview();
  const input = useRef<HTMLInputElement>(null);
  useSearchRequest(() => {
    input.current?.focus();
    input.current?.select();
  });

  return (
    <div className="flex min-w-0 flex-1 items-center justify-end gap-1 pb-1.5">
      <SearchInput
        ref={input}
        label="Search meetings and transcripts"
        placeholder="Search"
        value={text}
        onChange={(next) => set({ text: next })}
        onKeyDown={(event) => event.key === "Escape" && set({ text: "" })}
        className="mr-1 max-w-64 flex-1"
      />
      <FilterMenu />
      {room && (
        <IconButton
          label={hidden ? "Show preview" : "Hide preview"}
          onClick={toggle}
          className="hidden @4xl/meetings:inline-flex"
        >
          <PanelRight />
        </IconButton>
      )}
    </div>
  );
}
