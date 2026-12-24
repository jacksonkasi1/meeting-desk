import { PenLine } from "lucide-react";
import { Button } from "@/components/ui/button";

/** In place of the tools, while another window writes this text. */
export function Elsewhere({ onTakeBack }: { onTakeBack: () => void }) {
  return (
    <div data-bottom-bar className="writing-tools">
      <div className="writing-tools-row">
        <Button onClick={() => onTakeBack()} className="mx-auto rounded-full bg-raised shadow-card animate-rise-in">
          <PenLine /> Open in another window. Click to write here.
        </Button>
      </div>
    </div>
  );
}
