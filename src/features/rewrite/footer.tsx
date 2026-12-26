import { Button } from "@/components/ui/button";
import type { Card } from "./use-card";

/** What to do with the text on the card. */
export function Footer({ card }: { card: Card }) {
  const { text, writing, asked } = card.state;
  const changed = text?.changed ?? false;
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <Button variant="primary" size="sm" disabled={!changed || writing} onClick={() => void card.insert()}>
        Insert
      </Button>
      <Button size="sm" disabled={writing} onClick={() => void card.copy()}>
        Copy
      </Button>
      {asked && (
        <Button size="sm" variant="ghost" disabled={writing} onClick={() => card.run(asked)}>
          Regenerate
        </Button>
      )}
      <span className="flex-1" />
      {(changed || writing) && (
        <Button size="sm" variant="ghost" onClick={card.reset}>
          {writing ? "Stop" : "Original"}
        </Button>
      )}
    </div>
  );
}
