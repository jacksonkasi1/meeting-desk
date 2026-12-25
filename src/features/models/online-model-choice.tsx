import { Select } from "@/components/ui/select";
import { useAction } from "@/hooks/use-action";
import { modelsOf, ONLINE_APPS } from "@/lib/online-apps";
import { answerHere, answerOnline } from "@/stores/online";
import type { OnlineApp, OnlineAppInfo, OnlineModel } from "@/types";

/** No model is called this. */
const NONE = "-";

interface OnlineModelChoiceProps {
  app: OnlineApp;
  info?: OnlineAppInfo;
  chosen: OnlineModel | null;
}

/** Which model of a connected app answers in the Assistant, if any. */
export function OnlineModelChoice({ app, info, chosen }: OnlineModelChoiceProps) {
  const { busy, run } = useAction();
  const models = modelsOf(app, info, chosen);
  if (models.length === 0) return null;
  const choose = (id: string) => {
    const model = models.find((m) => m.id === id);
    void run(() => (model ? answerOnline(model) : answerHere()));
  };
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-8 gap-y-2">
      <span className="text-label text-muted">Model for the Assistant</span>
      <Select
        label={`Model of ${ONLINE_APPS[app].name} for the Assistant`}
        value={chosen?.app === app ? chosen.id : NONE}
        options={[{ value: NONE, label: "Not in use" }, ...models.map(({ id, name }) => ({ value: id, label: name }))]}
        onChange={choose}
        disabled={busy}
        className="w-56"
      />
    </div>
  );
}
