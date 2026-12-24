/** Rust shows what went wrong as a state of its own, so an answer is not waited for. */
export const tell = (answer: Promise<unknown>): void => void answer.catch(() => undefined);
