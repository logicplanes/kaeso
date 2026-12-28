import { useQuery } from "@tanstack/react-query";
import { ModelLabel, Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { catalogueModelQuery } from "~/api/queries/models";
import { modelName } from "~/format/models";
import { common } from "~/i18n/common";
import { useProviders } from "~/kaeso/providers";
import { onPress } from "~/shell/on-press";
import { useRememberRecent } from "~/shell/recent";
import { capabilities } from "./model-fields";

/** Opens Models › Prices on a model's price, `provider/model`, with its dialog when the person may change it. */
export type OpenPrices = (key: string, change: boolean) => void;

export const ModelBody = onPress(
  () => import("./model-body"),
  (m) => m.ModelBody,
  () => <Skeleton announce shape="fields" />,
);

export function ModelSheet({
  org,
  project,
  modelId,
  onClose,
  onPrices,
}: {
  org: string;
  project: string;
  modelId: string | undefined;
  onClose: () => void;
  onPrices: OpenPrices;
}) {
  const model = useQuery({ ...catalogueModelQuery(org, project, modelId ?? ""), enabled: !!modelId }).data;
  const providers = useProviders(org);
  return (
    <Sheet
      open={!!modelId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={modelId ? <SheetTitle org={org} project={project} modelId={modelId} /> : ""}
      subtitle={
        modelId &&
        model && (
          <ModelLabel
            className="max-w-full"
            provider={model.provider}
            providerName={providers.name(model.provider)}
            model={model.model_id}
            capabilities={capabilities(model.effective)}
          />
        )
      }
    >
      {modelId && <ModelBody key={modelId} org={org} project={project} modelId={modelId} onClose={onClose} onPrices={onPrices} />}
    </Sheet>
  );
}

function SheetTitle({ org, project, modelId }: { org: string; project: string; modelId: string }) {
  const model = useQuery(catalogueModelQuery(org, project, modelId));
  useRememberRecent(
    model.data ? { kind: "model", id: modelId, label: modelName(model.data), href: `/orgs/${org}/projects/${project}/models?model=${modelId}` } : null,
  );
  if (!model.data) return <>{common.model()}</>;
  const name = modelName(model.data);
  return name === model.data.model_id ? <span className="mono">{name}</span> : <>{name}</>;
}
