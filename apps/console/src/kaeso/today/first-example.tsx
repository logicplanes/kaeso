import { CodeBlock, sdkSnippets } from "@logicplanes/kaeso-ui";
import type { CatalogueModelView } from "~/api/generated/types";
import { useModelApiOrigin } from "~/auth/addresses";

/** The model a first request asks: the first that answers in text, which is what the example sends. */
const firstModel = (models: readonly CatalogueModelView[]): string =>
  (models.find((m) => m.effective.output_modalities?.includes("text")) ?? models[0]!).model_id;

/** The command that sends a project's first request. */
export function FirstExample({ models }: { models: readonly CatalogueModelView[] }) {
  const baseUrl = useModelApiOrigin();
  const command = sdkSnippets({ baseUrl, model: firstModel(models) }).find((s) => s.lang === "bash");
  return <CodeBlock className="max-w-full" lang="bash" code={command?.code} wrap="phone" />;
}
