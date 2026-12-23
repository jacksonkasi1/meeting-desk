import type { ReactNode } from "react";
import { Disclosure } from "@/components/ui/disclosure";

/** Rows most people never need, closed until asked for. */
export function AdvancedRows({ children }: { children: ReactNode }) {
  return (
    <Disclosure label="Advanced">
      {/* Lines the rows up with the cards above. */}
      <div className="-my-4 divide-y divide-line px-1">{children}</div>
    </Disclosure>
  );
}
