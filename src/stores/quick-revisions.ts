/**
 * Which state of each open note is on the screen. Rust refuses a save that is
 * based on another one. Outside of a store, because nothing shows it.
 */
export const revisions = new Map<string, number>();
