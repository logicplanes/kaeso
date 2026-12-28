import { forwardRef, lazy, Suspense, useEffect, useRef, useState, type HTMLAttributes } from "react";
import { Button, icons } from "@logicplanes/kaeso-ui";
import { useText } from "~/i18n/text";
import { useHydrating } from "~/shell/hydrating";
import { toast } from "~/shell/toast";

const PageMenu = lazy(() => import("~/shell/menus").then((m) => ({ default: m.PageMenu })));
const AddressPopover = lazy(() => import("~/shell/menus").then((m) => ({ default: m.AddressPopover })));
const COPIED_FOR = 1200;

// Every page is also built as Markdown at its address with .md, the home page as index.md.
export const markdownPath = (path: string) => (path === "/" ? "/index.md" : `${path}.md`);

const texts = new Map<string, Promise<string>>();

export function pageMarkdown(path: string): Promise<string> {
  const url = markdownPath(path);
  let text = texts.get(url);
  if (!text) {
    text = fetch(url).then((r) => (r.ok ? r.text() : Promise.reject(new Error(`${url}: ${r.status}`))));
    text.catch(() => texts.delete(url));
    texts.set(url, text);
  }
  return text;
}

// Safari copies only while the click is being handled, so the clipboard gets the page as a promise when it can,
// and the page starts loading as soon as a pointer or the keyboard reaches the button.
async function copyText(text: Promise<string>): Promise<void> {
  if (typeof ClipboardItem === "function" && navigator.clipboard?.write) {
    const blob = text.then((t) => new Blob([t], { type: "text/plain" }));
    blob.catch(() => undefined);
    await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
    await text;
  } else await navigator.clipboard.writeText(await text);
}

export const MoreButton = forwardRef<HTMLButtonElement, Omit<HTMLAttributes<HTMLButtonElement>, "children">>(function MoreButton(props, ref) {
  const t = useText();
  return <Button {...props} ref={ref} variant="ghost" size="sm" icon={icons.chevronDown} aria-label={t("page.more")} aria-haspopup="menu" />;
});

export const AddressButton = forwardRef<HTMLButtonElement, Omit<HTMLAttributes<HTMLButtonElement>, "children">>(function AddressButton(props, ref) {
  const t = useText();
  return (
    <Button {...props} ref={ref} variant="ghost" size="sm" aria-haspopup="dialog">
      {t("page.address")}
    </Button>
  );
});

export function PageActions({ path, examples = false }: { path: string; examples?: boolean }) {
  const t = useText();
  const [copied, setCopied] = useState(false);
  const [opening, setOpening] = useState(false);
  const [addressOpening, setAddressOpening] = useState(false);
  const hydrating = useHydrating();
  const moreButton = <MoreButton onClick={() => setOpening(true)} />;
  const addressButton = <AddressButton onClick={() => setAddressOpening(true)} />;
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const prefetch = () => void pageMarkdown(path).catch(() => undefined);
  const copy = () => {
    copyText(pageMarkdown(path)).then(
      () => {
        setCopied(true);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(false), COPIED_FOR);
      },
      () => toast.error(t("page.copyFailed"), { id: "copy-page" }),
    );
  };
  return (
    <div className="flex items-center gap-4 print:hidden">
      <Button
        size="sm"
        leadingIcon={copied ? icons.check : icons.copy}
        reserveLabels={[t("page.copy"), t("page.copied")]}
        onPointerEnter={prefetch}
        onFocus={prefetch}
        onClick={copy}
      >
        {copied ? t("page.copied") : t("page.copy")}
      </Button>
      {hydrating ? (
        moreButton
      ) : (
        <Suspense fallback={moreButton}>
          <PageMenu path={path} opening={opening} />
        </Suspense>
      )}
      {examples &&
        (hydrating ? (
          addressButton
        ) : (
          <Suspense fallback={addressButton}>
            <AddressPopover opening={addressOpening} />
          </Suspense>
        ))}
    </div>
  );
}
