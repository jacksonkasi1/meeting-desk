import type { Meeting } from "@/types";

const SECOND = 1000;
const MINUTE = 60_000;
const DAY = 86_400_000;

/** 4:05 or 1:04:05, for clocks and transcript timestamps. */
export function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / SECOND));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** 48 min, 1 hr 12 min or 35 sec, for prose. */
export function duration(ms: number): string {
  const seconds = Math.round(ms / SECOND);
  if (seconds < 60) return `${Math.max(0, seconds)} sec`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const rest = minutes % 60;
  const hours = Math.floor(minutes / 60);
  return rest ? `${hours} hr ${rest} min` : `${hours} hr`;
}

export function bytes(value: number): string {
  if (value <= 0) return "0 KB";
  const units = ["KB", "MB", "GB", "TB"];
  // Something is never shown as nothing.
  let size = Math.max(1, value / 1000);
  let unit = 0;
  while (size >= 999.5 && unit < units.length - 1) {
    size /= 1000;
    unit += 1;
  }
  const digits = unit >= 2 && size < 100 ? 1 : 0;
  return `${size.toFixed(digits)} ${units[unit]}`;
}

/** Memory is sold in binary gigabytes, unlike disk space. */
export function memory(value: number): string {
  const size = value / 1024 ** 3;
  return size < 1 ? `${Math.round(value / 1024 ** 2)} MB` : `${Number(size.toFixed(1))} GB`;
}

export function percent(fraction: number): string {
  return `${Math.floor(Math.min(1, Math.max(0, fraction)) * 100)}%`;
}

export function plural(count: number, one: string, many = `${one}s`): string {
  return `${count.toLocaleString()} ${count === 1 ? one : many}`;
}

/** Length and number of speakers, leaving out what is not known yet. */
export function meetingFacts(meeting: Pick<Meeting, "durationMs" | "speakerCount">): string[] {
  const { durationMs, speakerCount } = meeting;
  return [
    ...(durationMs > 0 ? [duration(durationMs)] : []),
    ...(speakerCount > 0 ? [plural(speakerCount, "speaker")] : []),
  ];
}

export function startOfDay(ms: number): number {
  return new Date(ms).setHours(0, 0, 0, 0);
}

export function time(ms: number): string {
  return new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(ms);
}

export function date(ms: number, now = Date.now()): string {
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  return new Intl.DateTimeFormat(undefined, {
    day: "numeric",
    month: "short",
    ...(sameYear ? {} : { year: "numeric" }),
  }).format(ms);
}

export function dateTime(ms: number, now = Date.now()): string {
  return `${date(ms, now)}, ${time(ms)}`;
}

/** How long ago, in words, and the date once that says more. */
export function ago(ms: number, now = Date.now()): string {
  const minutes = Math.floor((now - ms) / MINUTE);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${plural(minutes, "minute")} ago`;
  const hours = Math.floor(minutes / 60);
  if (ms >= startOfDay(now)) return `${plural(hours, "hour")} ago`;
  return ms >= startOfDay(startOfDay(now) - 1) ? `Yesterday, ${time(ms)}` : date(ms, now);
}

/** Today, Yesterday, Tomorrow, or the weekday. */
export function dayName(ms: number, now = Date.now()): string {
  // Rounded, because a day is 23 or 25 hours long when the clocks change.
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / DAY);
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days === -1) return "Tomorrow";
  return new Intl.DateTimeFormat(undefined, { weekday: "long" }).format(ms);
}

/** Today, Yesterday, or the weekday and date. */
export function dayHeading(ms: number, now = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / DAY);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  return `${dayName(ms, now)}, ${date(ms, now)}`;
}

export function suggestedTitle(now = Date.now()): string {
  const day = new Intl.DateTimeFormat(undefined, { weekday: "long" }).format(now);
  return `${day} meeting, ${date(now, now)}, ${time(now)}`;
}

export function fileName(path: string): string {
  return path.split("/").pop() || path;
}
