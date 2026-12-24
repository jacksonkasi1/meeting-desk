/** How long a scroll bar stays after the last movement. */
const STAYS_MS = 800;

/** What is edited watches its own elements, and would take the mark for a change. */
const EDITED = '[contenteditable="true"] *';

/**
 * Marks what is being scrolled, so that its bar shows also when the keyboard
 * moves it. See src/styles/scroll-bars.css.
 */
export function watchScrolling(): () => void {
  const timers = new Map<HTMLElement, ReturnType<typeof setTimeout>>();
  const onScroll = ({ target }: Event) => {
    if (!(target instanceof HTMLElement) || target.matches(EDITED)) return;
    const running = timers.get(target);
    if (running === undefined) target.dataset.scrolling = "";
    clearTimeout(running);
    const over = () => {
      timers.delete(target);
      delete target.dataset.scrolling;
    };
    timers.set(target, setTimeout(over, STAYS_MS));
  };
  // Scrolling does not bubble.
  document.addEventListener("scroll", onScroll, { capture: true, passive: true });
  return () => {
    document.removeEventListener("scroll", onScroll, { capture: true });
    timers.forEach((timer, element) => {
      clearTimeout(timer);
      delete element.dataset.scrolling;
    });
  };
}
