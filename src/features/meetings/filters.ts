import { create } from "zustand";
import { startOfDay } from "@/lib/format";
import type { MeetingQuery, MeetingStatus } from "@/types";

export type DateFilter = "any" | "today" | "week" | "month";
export type StatusFilter = "any" | "active" | "ready" | "needs_review" | "completed" | "problem";

const DAY = 86_400_000;
const DAYS_BACK: Record<Exclude<DateFilter, "any">, number> = { today: 0, week: 7, month: 30 };

const STATUSES: Record<StatusFilter, MeetingStatus[]> = {
  any: [],
  active: ["recording", "queued", "processing"],
  ready: ["ready"],
  needs_review: ["needs_review"],
  completed: ["completed"],
  problem: ["failed", "cancelled", "interrupted"],
};

export const DATE_OPTIONS: { value: DateFilter; label: string }[] = [
  { value: "any", label: "Any date" },
  { value: "today", label: "Today" },
  { value: "week", label: "Last 7 days" },
  { value: "month", label: "Last 30 days" },
];

export const STATUS_OPTIONS: { value: StatusFilter; label: string }[] = [
  { value: "any", label: "Any status" },
  { value: "active", label: "In progress" },
  { value: "ready", label: "Ready" },
  { value: "needs_review", label: "Needs review" },
  { value: "completed", label: "Reviewed" },
  { value: "problem", label: "Not transcribed" },
];

export type MeetingsTab = "all" | "folders";

interface Filters {
  text: string;
  date: DateFilter;
  status: StatusFilter;
}

const NONE: Filters = { text: "", date: "any", status: "any" };

export const isFiltered = ({ text, date, status }: Filters): boolean =>
  text.trim() !== "" || date !== "any" || status !== "any";

interface FilterState extends Filters {
  tab: MeetingsTab;
  /** The open folder. Only its meetings are listed and searched. */
  folderId: string | null;
  show: (tab: MeetingsTab, folderId?: string) => void;
  set: (patch: Partial<Filters>) => void;
  clear: () => void;
}

/** Shared so the filters survive opening a transcript and coming back. */
export const useFilters = create<FilterState>((set) => ({
  ...NONE,
  tab: "all",
  folderId: null,
  show: (tab, folderId) => set({ tab, folderId: folderId ?? null }),
  // The list of folders has no meetings to search, so searching leaves it.
  set: (patch) => set((s) => ({ ...patch, tab: s.folderId === null ? "all" : s.tab })),
  clear: () => set(NONE),
}));

export function toQuery(
  { text, date, status, folderId }: Filters & { folderId: string | null },
  now = Date.now(),
): MeetingQuery {
  return {
    text: text.trim() || null,
    statuses: STATUSES[status],
    fromMs: date === "any" ? null : startOfDay(now) - DAYS_BACK[date] * DAY,
    toMs: null,
    folderId,
  };
}

export interface ActiveFilter {
  label: string;
  clear: Partial<Filters>;
}

/** What the date and status filters are set to, in words, and how to undo each. */
export function activeFilters({ date, status }: Pick<Filters, "date" | "status">): ActiveFilter[] {
  const label = <T extends string>(options: { value: T; label: string }[], value: T) =>
    options.find((o) => o.value === value)?.label ?? value;
  return [
    ...(date === "any" ? [] : [{ label: label(DATE_OPTIONS, date), clear: { date: "any" as const } }]),
    ...(status === "any" ? [] : [{ label: label(STATUS_OPTIONS, status), clear: { status: "any" as const } }]),
  ];
}
