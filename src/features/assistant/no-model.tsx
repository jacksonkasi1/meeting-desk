import { Button } from "@/components/ui/button";
import { go } from "@/stores/nav";

export function NoModel() {
  return (
    <div className="flex flex-col items-start gap-3 rounded-card bg-subtle p-4">
      <p>The Assistant needs a model. Choose one that works on this Mac, or connect an online one.</p>
      <Button variant="primary" size="sm" onClick={() => go({ name: "models", show: "summaries" })}>
        Open AI Models
      </Button>
    </div>
  );
}
