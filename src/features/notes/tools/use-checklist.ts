import type { Editor } from "@tiptap/react";
import { closeHistory } from "@tiptap/pm/history";
import type { Node } from "@tiptap/pm/model";
import { useEffect, useState } from "react";
import { propose, revealProposal } from "../editor/proposal";
import { swap } from "../editor/swap";
import { toChecklist } from "../editor/to-checklist";

type Step = { kind: "proposed"; after: Node } | { kind: "applied"; before: Node; after: Node };

/** The same words as a checklist: shown first and decided like any other change. */
export function useChecklist(editor: Editor) {
  const [step, setStep] = useState<Step | null>(null);
  const after = step?.kind === "proposed" ? step.after : null;
  useEffect(() => {
    if (!after) return;
    propose(editor, after);
    revealProposal(editor);
    // What was written since is not in it.
    const changed = ({ transaction }: { transaction: { docChanged: boolean } }) => transaction.docChanged && setStep(null);
    editor.on("transaction", changed);
    return () => {
      editor.off("transaction", changed);
      propose(editor, null);
    };
  }, [editor, after]);

  const turnInto = (doc: Node) => {
    const { tr } = editor.state;
    if (swap(tr, doc)) editor.view.dispatch(closeHistory(tr));
  };
  return {
    step: step?.kind ?? null,
    start: () => {
      const { doc } = toChecklist(editor.state);
      if (!doc.eq(editor.state.doc)) setStep({ kind: "proposed", after: doc });
    },
    apply: () => {
      if (step?.kind !== "proposed") return;
      const before = editor.state.doc;
      turnInto(step.after);
      setStep({ kind: "applied", before, after: editor.state.doc });
    },
    undo: () => {
      if (step?.kind === "applied" && editor.state.doc.eq(step.after)) turnInto(step.before);
      setStep(null);
    },
    close: () => setStep(null),
  };
}
