/** A row of a list that opens as a whole. Pair with `ROW_BUTTON` on its name. */
export const ROW =
  "group relative flex items-center gap-3 rounded-card py-2.5 pr-2.5 pl-2.5 transition-colors hover:bg-hover has-[[data-nav-item]:active]:bg-press";

/** Covers the row, so clicking anywhere on it works. */
export const ROW_BUTTON =
  "block max-w-full truncate text-left text-body font-medium text-ink after:absolute after:inset-0 after:rounded-card focus-visible:outline-none focus-visible:after:outline-2 focus-visible:after:-outline-offset-2 focus-visible:after:outline-focus";

/** A button of a row that takes no room until the row is pointed at or has the keyboard. */
export const ROW_ACTION =
  "relative h-7 w-0 overflow-hidden text-muted opacity-0 group-focus-within:w-7 group-focus-within:opacity-100 group-hover:w-7 group-hover:opacity-100 aria-expanded:w-7 aria-expanded:opacity-100 [&_svg]:size-4";
