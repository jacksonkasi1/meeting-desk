import { BookOpen } from "lucide-react";
import { useRef } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { SearchInput } from "@/components/ui/search-input";
import { useSearchRequest } from "@/hooks/use-search-request";
import { FilterMenu } from "./filter-menu";
import { useFilters } from "./filters";
import { usePreview, useRoomForPreview } from "./use-preview";

/** Finding meetings, at the end of the line with the title. */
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
    <div className="flex min-w-0 items-center justify-end gap-1">
      <SearchInput
        ref={input}
        label="Search meetings and transcripts"
        placeholder="Filter by word"
        value={text}
        onChange={(next) => set({ text: next })}
        onKeyDown={(event) => event.key === "Escape" && set({ text: "" })}
        className="mr-1 w-52 @3xl:w-64"
      />
      <FilterMenu />
      {room && (
        <IconButton
          label={hidden ? "Show preview" : "Hide preview"}
          aria-pressed={!hidden}
          onClick={toggle}
          className="hidden @4xl/meetings:inline-flex"
        >
          <BookOpen />
        </IconButton>
      )}
    </div>
  );
}
