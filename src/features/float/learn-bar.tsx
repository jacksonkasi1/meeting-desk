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

/** A person corrected a word right after dictating it: it is saved after three seconds unless they say no. */
export function LearnBar({ place, offer: { word, added }, pointed }: LearnBarProps) {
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
        {added ? "Saved “" : "Save “"}
        <span dir="auto" className="truncate">{word}</span>
        {added ? "”" : "”?"}
      </span>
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
