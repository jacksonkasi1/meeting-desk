export interface TextPart {
  text: string;
  /** Where a click on it leads. */
  url?: string;
}

const LINK = /https?:\/\/[^\s<>"]+/giu;
/** Ends a sentence rather than an address. */
const TRAILING = /[.,;:!?'”’»…]+$/u;

const count = (text: string, pattern: RegExp) => text.match(pattern)?.length ?? 0;

function trimmed(found: string): string {
  let link = found.replace(TRAILING, "");
  // A bracket belongs to the address only if it was opened there.
  while (/[)\]}]$/.test(link) && count(link, /[)\]}]/g) > count(link, /[([{]/g)) {
    link = link.slice(0, -1).replace(TRAILING, "");
  }
  return link;
}

/** Only web addresses: anything else in a text stays text. */
function webAddress(link: string): string | undefined {
  try {
    const { protocol, hostname } = new URL(link);
    return (protocol === "https:" || protocol === "http:") && hostname ? link : undefined;
  } catch {
    return undefined;
  }
}

/** The whole text, in order, with the web addresses in it marked. */
export function splitLinks(text: string): TextPart[] {
  const parts: TextPart[] = [];
  let end = 0;
  for (const match of text.matchAll(LINK)) {
    // Inside another word it is part of something else, such as "javascript:https://".
    if (/[\p{L}\p{N}:/@.]/u.test(text[match.index - 1] ?? "")) continue;
    const link = trimmed(match[0]);
    const url = webAddress(link);
    if (!url) continue;
    if (match.index > end) parts.push({ text: text.slice(end, match.index) });
    parts.push({ text: link, url });
    end = match.index + link.length;
  }
  if (end < text.length) parts.push({ text: text.slice(end) });
  return parts;
}

const EMAIL = /^[^\s@:/]+@[^\s@:/]+\.[^\s@:/]+$/u;
const DOMAIN = /^[\p{L}\p{N}-]+(\.[\p{L}\p{N}-]+)+([/?#:]\S*)?$/u;

/** The address if notes may lead to it, else null. */
export function safeAddress(href: string | null | undefined): string | null {
  const address = href?.trim() ?? "";
  if (/^mailto:[^\s]+@[^\s]+$/i.test(address)) return address;
  return /\s/.test(address) ? null : (webAddress(address) ?? null);
}

/** What a person typed as an address, completed. Null when it is none. */
export function toAddress(typed: string): string | null {
  const text = typed.trim();
  if (EMAIL.test(text)) return `mailto:${text}`;
  return safeAddress(DOMAIN.test(text) ? `https://${text}` : text);
}

/** The address, if a text is nothing else. */
export function onlyAddress(text: string): string | null {
  const parts = splitLinks(text.trim());
  return parts.length === 1 ? (parts[0]?.url ?? null) : null;
}
