import type { Editor } from "@tiptap/react";
import { useEffect, useState } from "react";
import { type ChangeWork, useChanges } from "@/features/assistant/changes/use-changes";
import { useAssistant } from "@/stores/assistant-state";
import { saveNotes, useNotesStore } from "@/stores/notes";
import { showProposal } from "@/stores/proposals";
import { type TextKey, textOf } from "@/stores/texts";
import type { AssistantChange } from "@/types";
import { propose, revealProposal } from "../editor/proposal";
import { afterChanges } from "./after-changes";

const NONE: AssistantChange[] = [];

/** What the latest answer would change in this text. */
function useChangesHere(key: TextKey): { messageId: string; changes: AssistantChange[] } {
  const { meetingId, part } = textOf(key);
  const message = useAssistant((s) => s.conversation?.messages.at(-1));
  const about = ({ what }: AssistantChange) => what.kind === part && "meetingId" in what && what.meetingId === meetingId;
  const changes = message?.changes.filter(about) ?? NONE;
  return { messageId: message?.id ?? "", changes };
}

/**
 * A change that the Assistant proposes, shown in the text itself. It is the
 * same proposal as in the conversation, so deciding in one place is enough.
 */
export function useSuggestion(editor: Editor, key: TextKey) {
  const { messageId, changes } = useChangesHere(key);
  const { applyAll, applyingAll, of } = useChanges(messageId, changes);
  const [closed, setClosed] = useState("");
  const open = changes.filter(({ state }) => state === "proposed");
  const ids = open.map(({ id }) => id).join();
  // The app works out what a summary would be from what is saved.
  const version = useNotesStore((s) => (textOf(key).part === "notes" ? s.drafts[key]?.edits : s.drafts[key]?.saved));

  useEffect(() => {
    if (!ids) return;
    const changeIds = ids.split(",");
    let current = true;
    let hide = () => {};
    afterChanges(key, messageId, changeIds).then(
      (after) => {
        if (!current) return;
        propose(editor, after);
        if (after) hide = showProposal(key, { messageId, changeIds, reveal: () => revealProposal(editor) });
      },
      // The words are not there any more. Applying says so.
      () => current && propose(editor, null),
    );
    return () => {
      current = false;
      hide();
    };
  }, [editor, key, messageId, ids, version]);
  useEffect(() => {
    if (!ids) return;
    const shown = setTimeout(() => revealProposal(editor), 150);
    return () => {
      clearTimeout(shown);
      propose(editor, null);
    };
  }, [editor, ids]);

  const each = async (list: AssistantChange[], run: (work: ChangeWork) => Promise<void>) => {
    for (const change of list) await run(of(change));
  };
  const applied = changes.filter((change) => change.state === "applied" && change.canUndo && of(change).decidedHere);
  return {
    count: open.length,
    applied: applied.length > 0 && closed !== messageId,
    busy: applyingAll || changes.some((change) => of(change).busy),
    error: changes.map((change) => of(change).error).find(Boolean) ?? null,
    apply: async () => {
      await saveNotes(key);
      await applyAll();
    },
    reject: () => each(open, (work) => work.reject()),
    undo: async () => {
      await saveNotes(key);
      await each([...applied].reverse(), (work) => work.undo());
    },
    close: () => setClosed(messageId),
  };
}
