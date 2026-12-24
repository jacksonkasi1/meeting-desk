import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";
import { useFilters } from "@/features/meetings/filters";
import { useHiddenBacklog } from "@/stores/backlog";
import { useFolders } from "@/stores/folders";
import { useImports } from "@/stores/imports";
import { useJobs } from "@/stores/jobs";
import { useLayout } from "@/stores/layout";
import { useModels } from "@/stores/models";
import { useNav } from "@/stores/nav";
import { useNotesStore } from "@/stores/notes";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import { useToasts } from "@/stores/toasts";
import { backend } from "./mock/backend";

// jsdom has no layout, so the browser features that depend on it are stubbed.
class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}
vi.stubGlobal("ResizeObserver", Observer);
Element.prototype.scrollIntoView = () => undefined;
Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => undefined;
HTMLCanvasElement.prototype.getContext = (() => null) as HTMLCanvasElement["getContext"];
Object.defineProperties(HTMLElement.prototype, {
  offsetHeight: { configurable: true, get(this: HTMLElement) { return this.dataset.index ? 72 : 720; } },
  clientHeight: { configurable: true, get: () => 720 },
  clientWidth: { configurable: true, get: () => 1000 },
  offsetWidth: { configurable: true, get: () => 1000 },
  scrollTo: { configurable: true, value(this: HTMLElement, to: ScrollToOptions) {
    this.scrollTop = to.top ?? 0;
    this.dispatchEvent(new Event("scroll"));
  } },
});

export const system = { dark: false, listeners: new Set<() => void>() };
vi.stubGlobal("matchMedia", (query: string) => ({
  get matches() {
    return query.includes("dark") && system.dark;
  },
  addEventListener: (_: string, listener: () => void) => system.listeners.add(listener),
  removeEventListener: (_: string, listener: () => void) => system.listeners.delete(listener),
}));

interface Resettable {
  getInitialState: () => object;
  setState: (state: never, replace: true) => void;
}
const stores: Resettable[] = [
  useFilters,
  useFolders,
  useHiddenBacklog,
  useImports,
  useJobs,
  useLayout,
  useModels,
  useNav,
  useNotesStore,
  useRecording,
  useSettings,
  useToasts,
];

beforeEach(() => {
  system.dark = false;
  localStorage.clear();
  backend.reset();
  for (const store of stores) store.setState(store.getInitialState() as never, true);
});
afterEach(cleanup);
