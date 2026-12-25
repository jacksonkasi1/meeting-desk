import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";
import { useDictationHere } from "@/features/dictation/here";
import { useFilters } from "@/features/meetings/filters";
import { useAssistant } from "@/stores/assistant";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { useHiddenBacklog } from "@/stores/backlog";
import { useCalendar } from "@/stores/calendar";
import { forgetClaims } from "@/stores/claims";
import { useFolded } from "@/stores/folded";
import { useRecorderSetup } from "@/features/recording/recorder-setup";
import { usePreview } from "@/features/meetings/use-preview";
import { useFolders } from "@/stores/folders";
import { useImports } from "@/stores/imports";
import { useJobs } from "@/stores/jobs";
import { useLayout } from "@/stores/layout";
import { useLibrary } from "@/stores/library";
import { useModels } from "@/stores/models";
import { useNav } from "@/stores/nav";
import { useNotesStore } from "@/stores/notes";
import { useProposals } from "@/stores/proposals";
import { useQuickChat } from "@/stores/quick-chat";
import { useQuickNotes } from "@/stores/quick-notes";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import { useSetup } from "@/stores/setup";
import { useSidePanel } from "@/stores/side-panel";
import { useSummaryInfo } from "@/stores/text-sources";
import { useToasts } from "@/stores/toasts";
import { useWritingTools } from "@/stores/writing-tools";
import { backend } from "./mock/backend";

// Waiting ends as soon as it can. This only gives a busy Mac time.
configure({ asyncUtilTimeout: 5000 });

// jsdom has no layout, so the browser features that depend on it are stubbed.
const observers = new Set<Observer>();
class Observer {
  constructor(private changed: () => void) {
    observers.add(this);
  }
  tell() {
    this.changed();
  }
  observe() {}
  unobserve() {}
  disconnect() {
    observers.delete(this);
  }
}
/** As if everything changed its size. Only for observers that read sizes themselves. */
export const resizeAll = () => observers.forEach((observer) => observer.tell());
vi.stubGlobal("ResizeObserver", Observer);
Element.prototype.scrollIntoView = () => undefined;
Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => undefined;
// The editor of the notes has other keys elsewhere, and asks where its words are.
Object.defineProperty(navigator, "platform", { value: "MacIntel" });
const nowhere = () => Object.assign([], { item: () => null }) as unknown as DOMRectList;
Range.prototype.getClientRects = nowhere;
Range.prototype.getBoundingClientRect = () => new DOMRect();
document.elementFromPoint = () => null;
HTMLCanvasElement.prototype.getContext = (() => null) as HTMLCanvasElement["getContext"];
Object.defineProperties(HTMLElement.prototype, {
  offsetHeight: { configurable: true, get(this: HTMLElement) { return this.dataset.index ? 72 : 720; } },
  clientHeight: { configurable: true, get: () => 720 },
  clientWidth: { configurable: true, get: () => 1000 },
  offsetWidth: { configurable: true, get: () => 1000 },
  scrollTo: { configurable: true, value(this: HTMLElement, to: ScrollToOptions) {
    this.scrollTop = to.top ?? 0;
    this.dispatchEvent(new Event("scroll"));
    // As newer browsers do. An effect must not return it.
    return Promise.resolve();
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
  useAssistant,
  useAssistantFocus,
  useCalendar,
  useDictationHere,
  useFilters,
  useFolded,
  useFolders,
  useHiddenBacklog,
  useImports,
  useJobs,
  useLayout,
  useLibrary,
  useModels,
  useNav,
  useNotesStore,
  usePreview,
  useProposals,
  useQuickChat,
  useQuickNotes,
  useRecorderSetup,
  useRecording,
  useSettings,
  useSetup,
  useSidePanel,
  useSummaryInfo,
  useToasts,
  useWritingTools,
];

beforeEach(() => {
  system.dark = false;
  localStorage.clear();
  backend.reset();
  forgetClaims();
  history.replaceState(null, "", "/");
  for (const store of stores) store.setState(store.getInitialState() as never, true);
});
afterEach(cleanup);
