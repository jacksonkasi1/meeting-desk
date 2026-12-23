import { Cpu, FileBox, Users } from "lucide-react";
import type { ModelDescriptor } from "@/types";

/** Compact monochrome provider/model mark inside a quiet rounded tile. */
export function ProviderIcon({ descriptor, unverified }: { descriptor: ModelDescriptor; unverified?: boolean }) {
  const key = `${descriptor.maker} ${descriptor.name} ${descriptor.id}`.toLowerCase();
  const tile =
    "flex size-9 shrink-0 items-center justify-center rounded-control bg-button text-ink transition-colors group-hover:bg-press";

  if (descriptor.purpose === "speaker_diarization") {
    return (
      <span className={tile} aria-hidden>
        <Users strokeWidth={1.75} className="size-4.5 text-muted" />
      </span>
    );
  }
  if (key.includes("openai") || key.includes("whisper")) {
    return (
      <span className={tile} aria-hidden>
        <OpenAiMark />
      </span>
    );
  }
  if (key.includes("nvidia") || key.includes("parakeet")) {
    return (
      <span className={tile} aria-hidden>
        <NvidiaMark />
      </span>
    );
  }
  if (key.includes("alibaba") || key.includes("qwen")) {
    return (
      <span className={tile} aria-hidden>
        <AlibabaMark />
      </span>
    );
  }
  if (key.includes("mistral")) {
    return (
      <span className={tile} aria-hidden>
        <MistralMark />
      </span>
    );
  }
  return (
    <span className={tile} aria-hidden>
      {unverified ? (
        <FileBox strokeWidth={1.75} className="size-4.5 text-muted" />
      ) : (
        <Cpu strokeWidth={1.75} className="size-4.5 text-muted" />
      )}
    </span>
  );
}

function OpenAiMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-4.5" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 3a4.5 4.5 0 0 1 4.24 3 4.5 4.5 0 0 1 3.76 6.26A4.5 4.5 0 0 1 16.5 19a4.5 4.5 0 0 1-8.48 1A4.5 4.5 0 0 1 4 13.74 4.5 4.5 0 0 1 7.5 7 4.5 4.5 0 0 1 12 3Z" />
      <path d="M12 8.5v7M8.97 10.25l6.06 3.5M15.03 10.25l-6.06 3.5" />
    </svg>
  );
}

function NvidiaMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-4.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d="M3 12c2.2-3.5 5.4-5.2 9-5.2 3.6 0 6.8 1.7 9 5.2-2.2 3.5-5.4 5.2-9 5.2-3.6 0-6.8-1.7-9-5.2Z" />
      <circle cx="12" cy="12" r="2.5" fill="currentColor" stroke="none" />
    </svg>
  );
}

function AlibabaMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-4.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 3 19.8 7.5v9L12 21l-7.8-4.5v-9L12 3Z" />
      <path d="M9.5 11.5a2.5 2.5 0 1 1 5 0 2.5 2.5 0 0 1-5 0ZM13.5 13.5l2 2" />
    </svg>
  );
}

function MistralMark() {
  return (
    <svg viewBox="0 0 24 24" className="size-4.5" fill="currentColor">
      <rect x="4" y="5" width="3" height="3" rx="0.5" />
      <rect x="17" y="5" width="3" height="3" rx="0.5" />
      <rect x="4" y="9" width="6" height="3" rx="0.5" />
      <rect x="14" y="9" width="6" height="3" rx="0.5" />
      <rect x="4" y="13" width="16" height="3" rx="0.5" />
      <rect x="4" y="17" width="3" height="3" rx="0.5" />
      <rect x="10.5" y="17" width="3" height="3" rx="0.5" />
      <rect x="17" y="17" width="3" height="3" rx="0.5" />
    </svg>
  );
}
