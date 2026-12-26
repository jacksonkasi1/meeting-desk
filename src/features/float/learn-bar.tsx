import { BookA, Check, X } from "lucide-react";
import { BarButton } from "@/features/dictation/bar-button";
import { cn } from "@/lib/cn";
import { float } from "@/services/float";
import type { FloatPlace, LearnOffer } from "@/types";
import { FloatButton, WORDS } from "./float-button";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface LearnBarProps {
  place: FloatPlace;
  offer: LearnOffer;
  pointed: string | null;
}

const CLOSE = "Don't save";

/**
 * A person corrected a word right after dictating it. A misheard name is saved after three seconds unless they say
 * no; any other word only if they choose Save. Several corrected words are asked about one after the other.
 */
export function LearnBar({ place, offer: { heard, word, added, more }, pointed }: LearnBarProps) {
  const Icon = added ? Check : BookA;
  return (
    <section
      aria-label="Dictionary"
      className={cn(
        "flex h-dictation-row max-w-full items-center gap-2 rounded-full border border-float-line bg-float pr-2 pl-3 text-label text-float-ink animate-float-in",
        ORIGIN[place],
      )}
    >
      <Icon aria-hidden className="size-4 shrink-0 text-float-accent" />
      <span role="status" className="flex min-w-0 font-medium whitespace-pre">
        {added ? "Saved " : "Save "}
        {heard && (
          <>
            <span dir="auto" className="truncate">“{heard}”</span>
            <span aria-hidden> → </span>
            <span className="sr-only"> as </span>
          </>
        )}
        <span dir="auto" className="truncate">“{word}”</span>
        {!added && "?"}
      </span>
      {more > 0 && (
        <span className="shrink-0 text-caption text-float-muted tabular-nums">
          <span aria-hidden>+{more}</span>
          <span className="sr-only">{more === 1 ? "One more word follows" : `${more} more words follow`}</span>
        </span>
      )}
      <FloatButton
        point="learn"
        pointed={pointed}
        onPress={() => tell(float.learn(added ? "undo" : "add"))}
        className={cn(WORDS, "ml-1 h-7", !added && "bg-accent-solid text-white data-pointed:bg-accent-solid-hover")}
      >
        {added ? "Undo" : "Save"}
      </FloatButton>
      <BarButton label={added ? "Close" : CLOSE} pointed={pointed === (added ? "Close" : CLOSE)} onPress={() => tell(float.learn("close"))}>
        <X strokeWidth={2.5} />
      </BarButton>
    </section>
  );
}
