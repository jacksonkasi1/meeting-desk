import type { AppError, ErrorCode } from "@/types";

export function fail(code: ErrorCode, message: string, action: string | null = null): never {
  const error: AppError = { code, message, action };
  throw error;
}

export function found<T>(value: T | undefined): T {
  return value ?? fail("not_found", "That item no longer exists.", "Go back and refresh the list.");
}
