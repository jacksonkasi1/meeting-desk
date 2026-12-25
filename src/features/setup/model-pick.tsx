import { useState } from "react";
import { Disclosure } from "@/components/ui/disclosure";
import { RowGroup } from "@/components/ui/rows";
import { ModelRow } from "@/features/models/model-row";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import type { ModelInfo } from "@/types";

interface ModelPickProps {
  title: string;
  hint?: string;
  /** The one to start with, or the one in use. */
  main: ModelInfo | undefined;
  others: ModelInfo[];
  /** What opens the rest, such as "Other speech models". */
  othersLabel: string;
  recommended: (model: ModelInfo) => boolean;
  blocked: boolean;
  /** It is not the main thing of its step, so its button does not stand out. */
  quiet?: boolean;
}

const LIST = "@container divide-y divide-line";

/** One model to choose, with its size and its download, and the rest behind one line. */
export function ModelPick({ title, hint, main, others, othersLabel, recommended, blocked, quiet = false }: ModelPickProps) {
  const [openId, setOpenId] = useState<string | null>(null);
  if (!main) return null;
  const row = (model: ModelInfo) => {
    const { id } = model.descriptor;
    return (
      <ModelRow
        key={id}
        model={model}
        main={model === main && !quiet}
        recommended={recommended(model)}
        blocked={blocked}
        open={id === openId}
        onToggle={() => setOpenId(id === openId ? null : id)}
      />
    );
  };
  return (
    <div onKeyDown={onArrowKeys} className="mb-7">
      {/* Closer to the line that opens the rest than to the next group. */}
      <div className={others.length > 0 ? "-mb-5" : undefined}>
        <RowGroup title={title} hint={hint}>
          <ul className={LIST}>{row(main)}</ul>
        </RowGroup>
      </div>
      {others.length > 0 && (
        <Disclosure label={othersLabel} panelClassName="rounded-card px-4 py-0">
          <ul className={LIST}>{others.map(row)}</ul>
        </Disclosure>
      )}
    </div>
  );
}
