import { forwardRef, useId, useRef, useState, type ClipboardEvent, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { copyText } from "../../utils/copy-text.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { CodeBlock, type CodeTab } from "../code-block/code-block.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_MOMENTS_VARIANTS = {
  secret: {
    md: { classes: "rounded-field bg-fill-1 shadow-ring min-h-36 px-16 py-8", description: "The secret as a read-only field, as high as the button beside it" },
  },
} as const;
export const KAESO_MOMENTS_DEFAULT_VARIANTS = { secret: "md" } as const;

export interface SnippetOptions {
  baseUrl: string;
  apiKey?: string | undefined;
  model?: string | undefined;
}

export function sdkSnippets({ baseUrl, apiKey = "$KAESO_API_KEY", model = "gpt-5" }: SnippetOptions): CodeTab[] {
  const envKey = apiKey.startsWith("$") ? `os.environ["${apiKey.slice(1)}"]` : `"${apiKey}"`;
  const nodeKey = apiKey.startsWith("$") ? `process.env.${apiKey.slice(1)}` : `"${apiKey}"`;
  return [
    {
      label: "Python",
      lang: "python",
      code: `from openai import OpenAI\n${apiKey.startsWith("$") ? "import os\n" : ""}\nclient = OpenAI(\n    base_url="${baseUrl}/v1",\n    api_key=${envKey},\n)\n\nresponse = client.responses.create(\n    model="${model}",\n    input="Write one sentence about gateways.",\n)\nprint(response.output_text)`,
    },
    {
      label: "Node",
      lang: "ts",
      code: `import OpenAI from "openai";\n\nconst client = new OpenAI({\n  baseURL: "${baseUrl}/v1",\n  apiKey: ${nodeKey},\n});\n\nconst response = await client.responses.create({\n  model: "${model}",\n  input: "Write one sentence about gateways.",\n});\nconsole.log(response.output_text);`,
    },
    {
      label: "curl",
      lang: "bash",
      code: `${apiKey.startsWith("$") ? "" : `KAESO_API_KEY=${apiKey}\n`}curl ${baseUrl}/v1/responses \\\n  -H "Authorization: Bearer ${apiKey.startsWith("$") ? apiKey : "$KAESO_API_KEY"}" \\\n  -H "Content-Type: application/json" \\\n  -d '{\n    "model": "${model}",\n    "input": "Write one sentence about gateways."\n  }'`,
    },
  ];
}

export interface SecretRevealProps extends Partial<SnippetOptions> {
  secret: string;
  kind?: "key" | "secret" | "token" | "link" | undefined;
  name?: ReactNode | undefined;
  onCopied?: (() => void) | undefined;
  snippets?: CodeTab[] | false | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A secret as Kaeso's lists show it: what it begins with and its last four characters. A short one stays whole. */
function shortened(secret: string): string {
  const start = (/^(?:[a-z]+[-_])*/.exec(secret)?.[0].length ?? 0) + 6;
  return secret.length > start + 8 ? `${secret.slice(0, start)}…${secret.slice(-4)}` : secret;
}

function envAndSnippets(secret: string, baseUrl: string, model: string | undefined): CodeTab[] {
  return [
    { label: ".env", lang: "dotenv", code: `KAESO_BASE_URL=${baseUrl}/v1\nKAESO_API_KEY=${secret}` },
    // Pasted into a shell, a command has to work as it stands; code reads the key from where the .env put it.
    ...sdkSnippets({ baseUrl, ...(model ? { model } : {}) }).map((tab) =>
      tab.lang === "bash" ? { ...tab, code: `KAESO_API_KEY=${secret}\n${tab.code}` } : tab,
    ),
  ];
}

export const SecretReveal = forwardRef<HTMLDivElement, SecretRevealProps>(function SecretReveal(
  { secret, kind = "key", name, baseUrl, model, onCopied, snippets, className, "data-force": force },
  ref,
) {
  const t = useUiText();
  const note = useId();
  const field = useRef<HTMLDivElement>(null);
  // Kept with the secret it is about, so another one starts afresh.
  const [last, setLast] = useState(force ? { secret, copied: force === "copied" } : null);
  const copied = last?.secret === secret && last.copied;
  const failed = last?.secret === secret && !last.copied;
  const copyLabel = t("secretReveal.copyKey", "Copy {kind, select, secret {secret} token {token} link {link} other {key}}", { kind });
  const done = t("copyButton.copied", "Copied");
  const short = shortened(secret);
  const tabs = snippets ?? (baseUrl !== undefined && envAndSnippets(secret, baseUrl, model));
  const wasCopied = () => {
    setLast({ secret, copied: true });
    onCopied?.();
  };
  const copy = async () => {
    if (await copyText(secret)) return wasCopied();
    setLast({ secret, copied: false });
    field.current?.focus();
  };
  const copiedByHand = (e: ClipboardEvent) => {
    const text = window.getSelection()?.toString() ?? "";
    const whole = text.replaceAll(short, secret);
    if (!whole.includes(secret)) return;
    if (whole !== text) {
      e.preventDefault();
      e.clipboardData.setData("text/plain", whole);
    }
    wasCopied();
  };
  return (
    <div ref={ref} className={cn("@container flex w-full flex-col gap-24", className)} onCopy={copiedByHand}>
      <div className="flex flex-col gap-8">
        <div className="flex gap-8 dialog-narrow:flex-col">
          <div
            ref={field}
            tabIndex={0}
            role="textbox"
            aria-readonly
            aria-label={
              typeof name === "string"
                ? t("secretReveal.keyFor", "{kind, select, secret {Secret} token {Token} link {Link} other {Key}} for {name}", { kind, name })
                : t("secretReveal.key", "{kind, select, secret {Secret} token {Token} link {Link} other {Key}}", { kind })
            }
            onFocus={(e) => window.getSelection()?.selectAllChildren(e.currentTarget)}
            onClick={(e) => window.getSelection()?.selectAllChildren(e.currentTarget)}
            className={cn(
              "min-w-0 flex-1 cursor-text mono text-small leading-code break-all text-balance text-fg select-all focus-ring",
              KAESO_MOMENTS_VARIANTS.secret.md.classes,
            )}
          >
            {secret}
          </div>
          <Button
            data-autofocus
            variant={copied ? "secondary" : "primary"}
            leadingIcon={copied ? icons.check : icons.copy}
            reserveLabels={[copyLabel, done]}
            aria-describedby={note}
            onClick={copy}
            className="foot:in-data-phone-layer:min-h-48"
          >
            {copied ? done : copyLabel}
          </Button>
        </div>
        <p id={note} aria-live="polite" className={cn("text-small", failed ? "text-warning-text" : "text-fg-secondary")}>
          {failed
            ? t("secretReveal.failed", "Copying didn't work. The text is selected: copy it by hand.")
            : t("secretReveal.shownOnce", "Shown once. Store it now.")}
        </p>
        <span aria-live="polite" className="sr-only">
          {copied ? done : ""}
        </span>
      </div>
      {tabs && (
        <CodeBlock
          tabs={tabs.map((tab) => (tab.code.includes(secret) ? { ...tab, code: tab.code.replaceAll(secret, short), copies: tab.code } : tab))}
          onCopy={(code) => code.includes(secret) && wasCopied()}
        />
      )}
    </div>
  );
});
SecretReveal.displayName = "SecretReveal";
