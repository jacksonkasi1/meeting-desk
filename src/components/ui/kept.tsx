import { memo, type ReactNode } from "react";

interface KeptProps {
  open: boolean;
  children: ReactNode;
}

/** What slides away goes on showing what it showed last, although there is nothing to show any more. */
export const Kept = memo(
  function Kept({ children }: KeptProps) {
    return children;
  },
  (_, next) => !next.open,
);
