import { Minus } from "lucide-react";
import { cn } from "@/lib/cn";
import type { ModelDescriptor } from "@/types";
import { languageRatings, type Rating, speedRating } from "./model-facts";

/** How well a model knows the usual languages and how quick it is, in one line. */
export function Ratings({ model }: { model: ModelDescriptor }) {
  const speed = speedRating(model);
  return (
    <ul className="grid grid-cols-2 gap-x-4 gap-y-1.5 text-label @xl:grid-cols-4">
      {[...languageRatings(model), ...(speed ? [speed] : [])].map((rating) => (
        <RatingItem key={rating.id} rating={rating} />
      ))}
    </ul>
  );
}

function RatingItem({ rating: { label, level, word } }: { rating: Rating }) {
  return (
    <li className="flex items-center gap-2">
      {level ? <Bars level={level} /> : <Minus aria-hidden className="size-4 text-muted" />}
      <span className={cn("whitespace-nowrap", level === null && "text-muted")}>
        {label} <span className="text-muted">{word}</span>
      </span>
    </li>
  );
}

const HEIGHTS = ["h-1.5", "h-2.5", "h-3.5"];

function Bars({ level }: { level: number }) {
  return (
    <span aria-hidden className="flex w-4 items-end gap-0.5">
      {HEIGHTS.map((height, index) => (
        <span
          key={height}
          className={cn("w-1 rounded-full", height, index < level ? "bg-accent" : "bg-press")}
        />
      ))}
    </span>
  );
}
