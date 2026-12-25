import { useAssistant } from "@/stores/assistant";
import { useAssistantModelMissing } from "@/stores/models";
import { Announcer } from "./announcer";
import { Composer } from "./composer";
import { MessageList } from "./message-list";
import { NoModel } from "./no-model";
import { Welcome } from "./welcome";

/** The conversation above the field to write in. */
export function Chat({ full }: { full: boolean }) {
  const conversation = useAssistant((s) => s.conversation);
  const missing = useAssistantModelMissing();
  return (
    <>
      {full && <h2 className="sr-only">Conversation</h2>}
      {conversation ? (
        <MessageList key={conversation.info.id} messages={conversation.messages} />
      ) : (
        <Welcome ready={!missing} />
      )}
      <div className="mx-auto w-full max-w-talk shrink-0 px-4 pb-4">
        {missing ? <NoModel /> : <Composer />}
      </div>
      <Announcer />
    </>
  );
}
