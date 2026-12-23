export type Handler = (event: { payload: unknown }) => void;

const handlers = new Map<string, Set<Handler>>();

export const bus = {
  listen(event: string, handler: Handler): () => void {
    const set = handlers.get(event) ?? new Set();
    handlers.set(event, set.add(handler));
    return () => set.delete(handler);
  },
  emit(event: string, payload: unknown = null): void {
    handlers.get(event)?.forEach((handler) => handler({ payload: structuredClone(payload) }));
  },
};
