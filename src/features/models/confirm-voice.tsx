import { Confirm } from "@/components/ui/confirm";
import { VOICE_SERVICES } from "@/lib/voice-services";
import { chooseVoice } from "@/stores/online";
import type { VoiceService } from "@/types";

interface ConfirmVoiceProps {
  service: VoiceService;
  /** It was connected a moment ago, which was another question. */
  justConnected?: boolean;
  onClose: () => void;
}

/** Says that sound is sent, and to whom, before any is. */
export function ConfirmVoice({ service, justConnected, onClose }: ConfirmVoiceProps) {
  const { name, company, needsKey } = VOICE_SERVICES[service];
  return (
    <Confirm
      title={`Use ${name} for voice to text?`}
      confirmLabel={`Use ${name}`}
      tone="primary"
      onConfirm={() => chooseVoice(service)}
      onClose={onClose}
    >
      {justConnected && <p>{name} is connected. This is a separate question, about your voice.</p>}
      <p>
        While {name} is chosen, the <strong className="font-medium text-ink">sound</strong> of your
        dictations and recordings is sent to {company}, with names from your dictionary.
      </p>
      {needsKey ? (
        <p>
          It also writes the finished transcript of new meetings and of files you add. {name} bills
          your account for each minute.
        </p>
      ) : (
        <p>
          It uses your ChatGPT plan's allowance. It is experimental and may miss words. The finished
          transcript is still written on this Mac.
        </p>
      )}
      <p>Speakers (Speaker 1, 2) are always told apart on this Mac.</p>
      <p>Does your organisation allow this? Ask before you use it for confidential meetings.</p>
    </Confirm>
  );
}
