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

const CLOSE = "Not now";

/** A person corrected a word right after dictating it: a slim offer to remember it, for three seconds. */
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
        {added ? "Added “" : "Always write “"}
        <span dir="auto" className="truncate">{word}</span>
        {added ? "”" : "”?"}
      </span>
      <FloatButton
        point="learn"
        pointed={pointed}
        onPress={() => tell(float.learn(added ? "undo" : "add"))}
        className={cn(WORDS, "ml-1 h-7", !added && "bg-accent-solid text-white data-pointed:bg-accent-solid-hover")}
      >
        {added ? "Undo" : "Add"}
      </FloatButton>
      <BarButton label={CLOSE} pointed={pointed === CLOSE} onPress={() => tell(float.learn("close"))}>
        <X strokeWidth={2.5} />
      </BarButton>
    </section>
  );
}
