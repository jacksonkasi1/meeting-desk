/** A row of a list that opens as a whole. Pair with `ROW_BUTTON` on its name. */
export const ROW =
  "group relative flex items-center gap-3 rounded-card py-2.5 pr-2 pl-2.5 transition-colors hover:bg-hover";

/** Covers the row, so clicking anywhere on it works. */
export const ROW_BUTTON =
  "block max-w-full truncate text-left text-body font-medium text-ink after:absolute after:inset-0 after:rounded-card focus-visible:outline-none focus-visible:after:outline-2 focus-visible:after:-outline-offset-2 focus-visible:after:outline-focus";
