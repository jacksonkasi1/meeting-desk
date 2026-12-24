import { create } from "zustand";
import { toAppError } from "@/services/api";
import type { AppError } from "@/types";

export interface Toast {
  id: number;
  /** `info` says that something was done, `hint` what to do instead. */
  tone: "info" | "hint" | "error";
  message: string;
  /** What a person can do about it, in words. */
  action: string | null;
  button?: ToastButton;
}

export interface ToastButton {
  label: string;
  run: () => void;
}

interface ToastState {
  toasts: Toast[];
  dismiss: (id: number) => void;
}

/** More than this at once is noise; the oldest is dropped. */
const MAX_TOASTS = 3;
let nextId = 1;

export const useToasts = create<ToastState>((set) => ({
  toasts: [],
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

function push(toast: Omit<Toast, "id">) {
  useToasts.setState((s) => {
    const others = s.toasts.filter((t) => t.message !== toast.message);
    return { toasts: [...others, { ...toast, id: nextId++ }].slice(-MAX_TOASTS) };
  });
}

export const notify = (message: string, button?: ToastButton) =>
  push({ tone: "info", message, action: null, button });

export const notifyHint = (message: string) => push({ tone: "hint", message, action: null });

export const notifyError = (error: AppError) =>
  push({ tone: "error", message: error.message, action: error.action });

/** Trouble that one press can lead out of. */
export const notifyFixable = (error: AppError, button: ToastButton) =>
  push({ tone: "error", message: error.message, action: error.action, button });

/** Runs an action and reports a failure. Resolves to undefined when it fails. */
export async function attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
  try {
    return await action();
  } catch (cause) {
    const error = toAppError(cause);
    if (error.code !== "cancelled") notifyError(error);
    return undefined;
  }
}
