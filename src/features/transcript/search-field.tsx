import { ChevronDown, ChevronUp } from "lucide-react";
import type { KeyboardEvent, Ref } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { SearchInput } from "@/components/ui/search-input";
import type { TranscriptSearch } from "./use-search";

export function SearchField({ search, ref }: { search: TranscriptSearch; ref?: Ref<HTMLInputElement> }) {
  const { query, count, position, step, close, setQuery } = search;
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter") step(event.shiftKey ? -1 : 1);
    else if (event.key === "Escape") close();
  };
  const summary = count === 0 ? "No matches" : `${position + 1} of ${count.toLocaleString()}`;
  return (
    <div role="search" className="flex min-w-0 flex-1 items-center justify-end gap-1">
      <span role="status" className="px-2 text-label whitespace-nowrap text-muted tabular-nums">
        {query.trim() && summary}
      </span>
      <SearchInput
        ref={ref}
        autoFocus
        label="Search transcript"
        placeholder="Search transcript"
        value={query}
        onChange={setQuery}
        onKeyDown={onKeyDown}
        className="w-64"
      />
      <IconButton
        label="Previous match"
        hint="Previous match, Shift Return"
        disabled={count === 0}
        onClick={() => step(-1)}
      >
        <ChevronUp />
      </IconButton>
      <IconButton
        label="Next match"
        hint="Next match, Return"
        disabled={count === 0}
        onClick={() => step(1)}
      >
        <ChevronDown />
      </IconButton>
      <Button variant="ghost" onClick={close}>
        Done
      </Button>
    </div>
  );
}
