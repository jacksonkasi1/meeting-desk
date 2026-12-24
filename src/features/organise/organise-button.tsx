import { WandSparkles } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { OrganiseDialog } from "./organise-dialog";

export function OrganiseButton() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="ghost" onClick={() => setOpen(true)}>
        <WandSparkles /> Organise
      </Button>
      {open && <OrganiseDialog onClose={() => setOpen(false)} />}
    </>
  );
}
