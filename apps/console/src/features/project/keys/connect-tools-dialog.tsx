import { Button, Code, CodeText, CopyButton, Dialog, Link, Text } from "@logicplanes/kaeso-ui";
import { Fragment } from "react";
import { instanceOrigin } from "~/auth/addresses";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";

// The organization and project go by their ids, which need no quoting in any shell.
export function setupCommand(origin: string, org: string, project: string): string {
  return `kaeso setup --instance ${origin} --org ${org} --project ${project}`;
}

export function ConnectToolsDialog({ org, project, open, onClose }: { org: string; project: string; open: boolean; onClose: () => void }) {
  const command = setupCommand(instanceOrigin(), org, project);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      size="md"
      title={t("keys.connectTools", "Connect a coding tool")}
      footer={
        <Dialog.Close>
          <Button>{t("common.close", "Close")}</Button>
        </Dialog.Close>
      }
    >
      <div className="flex flex-col gap-12">
        <Text>
          {t(
            "keys.connectToolsHint",
            "Run this in a terminal on your computer. It signs you in, gives each coding tool it finds a key of its own for this project, and points the tool at Kaeso.",
          )}
        </Text>
        <span className="flex min-w-0 items-start gap-8">
          {/* Lines break only between arguments, never inside `--project`. */}
          <Text as="span" className="min-w-0">
            <Code>
              {command.split(" ").map((part, i) => (
                <Fragment key={i}>
                  {i > 0 && " "}
                  <span className="whitespace-nowrap">{part}</span>
                </Fragment>
              ))}
            </Code>
          </Text>
          <CopyButton value={command} label={t("keys.copySetup", "Copy the setup command")} size="xs" />
        </span>
        <Text tone="secondary">
          <CodeText
            text={t(
              "keys.connectToolsWhich",
              "It sets up Claude Code, Codex, OpenCode and Gemini CLI, keeps a backup of their settings, and puts them back with `kaeso setup --undo`.",
            )}
          />
        </Text>
        <span className="flex flex-wrap gap-16">
          <Link variant="action" href={docsPage("/cli/install")} external>
            {t("keys.installCli", "Install the kaeso command")}
          </Link>
          <Link variant="action" href={docsPage("/cli/setup")} external>
            {t("keys.readSetup", "Read about kaeso setup")}
          </Link>
        </span>
      </div>
    </Dialog>
  );
}
