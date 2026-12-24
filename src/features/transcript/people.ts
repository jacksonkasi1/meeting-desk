import { plural } from "@/lib/format";
import type { Speaker } from "@/types";

const NUMBERED = /^Speaker \d+$/;

/** Those with a name first. Voices nobody has named are only counted. */
export function peopleOf(speakers: Speaker[]): string[] {
  if (speakers.length === 0) return [];
  const named = speakers.filter(({ name }) => !NUMBERED.test(name));
  if (named.length === 0) return [plural(speakers.length, "speaker")];
  return [...named, ...speakers.filter((speaker) => !named.includes(speaker))].map(({ name }) => name);
}
