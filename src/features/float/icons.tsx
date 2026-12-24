import type { ReactNode } from "react";

const Icon = ({ children }: { children: ReactNode }) => (
  <svg
    aria-hidden
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.5}
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    {children}
  </svg>
);

/** Filled, so that it can be told at this size on any desktop. */
export const MicIcon = () => (
  <Icon>
    <rect x="5.75" y="1.5" width="4.5" height="8" rx="2.25" fill="currentColor" stroke="none" />
    <path d="M3.25 7.75a4.75 4.75 0 0 0 9.5 0M8 12.5v2" />
  </Icon>
);

export const RecordIcon = () => (
  <Icon>
    <circle cx="8" cy="8" r="6.25" />
    <circle cx="8" cy="8" r="3.25" fill="currentColor" stroke="none" />
  </Icon>
);

export const NoteIcon = () => (
  <Icon>
    <path d="M9.5 13.5h-6a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v6zM9.5 13.5v-3a1 1 0 0 1 1-1h3M5.25 5.5h5.5M5.25 8h2.5" />
  </Icon>
);
