import type { AppError } from "@/types";

/** What went wrong and what to do about it, as sentences in one paragraph. */
export function errorText({ message, action }: Pick<AppError, "message" | "action">): string {
  return [message, action]
    .filter((part): part is string => Boolean(part))
    .map((part) => (/[.!?…]$/.test(part) ? part : `${part}.`))
    .join(" ");
}
