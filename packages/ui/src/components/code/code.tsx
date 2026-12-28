import { Fragment, forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { plainText } from "../../utils/figures.js";
import { softBreaks } from "../../utils/soft-breaks.js";

export const KAESO_CODE_VARIANTS = {
  /** @deprecated The next minor release removes it: code in a sentence has one shape. */
  shape: {
    auto: { classes: "rounded-code", description: "The one shape (default)" },
    pill: { classes: "rounded-pill", description: "Deprecated: a pill" },
    rounded: { classes: "rounded-code", description: "Deprecated: the same as `auto`" },
  },
  flow: {
    text: { classes: "box-decoration-clone", description: "In a sentence (default)" },
    cell: { classes: "", description: "In a narrow table column" },
    /** @deprecated The next minor release removes it; `text` keeps a name whole by itself. */
    box: { classes: "box-decoration-clone", description: "Deprecated: the same as `text`" },
  },
} as const;
export const KAESO_CODE_DEFAULT_VARIANTS = { shape: "auto", flow: "text" } as const;

export interface CodeProps extends HTMLAttributes<HTMLElement> {
  /** @deprecated The next minor release removes it: code in a sentence has one shape. */
  shape?: keyof typeof KAESO_CODE_VARIANTS.shape | undefined;
  flow?: keyof typeof KAESO_CODE_VARIANTS.flow | undefined;
  whole?: boolean | undefined;
}

// About half a phone's line, and a third of one in a table: up to here a name fits wherever a sentence does.
const WHOLE = { text: 24, box: 24, cell: 16 };

// Browsers break a line after any hyphen, so `gpt-5-mini` and `--project` would come apart.
function words(text: string, whole: number): ReactNode[] {
  return text.split(/(\s+)/).map((word, i) => {
    if (word.length > whole)
      return softBreaks(word).map((piece, k) => (
        <Fragment key={`${i}.${k}`}>
          {k > 0 && <wbr />}
          {piece}
        </Fragment>
      ));
    return /[-/]/.test(word) ? (
      <span key={i} className="whitespace-nowrap">
        {word}
      </span>
    ) : (
      word
    );
  });
}

export const Code = forwardRef<HTMLElement, CodeProps>(function Code({ shape = "auto", flow = "text", whole: kept, className, children, ...props }, ref) {
  const text = plainText(children);
  const whole = kept || (text !== undefined && text.length <= WHOLE[flow]);
  return (
    <code
      ref={ref}
      className={cn(
        "code-mark mono text-fg",
        whole ? "whitespace-nowrap" : "wrap-anywhere",
        KAESO_CODE_VARIANTS.flow[flow].classes,
        KAESO_CODE_VARIANTS.shape[shape].classes,
        className,
      )}
      {...props}
    >
      {text === undefined || whole ? children : words(text, WHOLE[flow])}
    </code>
  );
});
Code.displayName = "Code";

export interface CodeTextProps {
  text: string;
}

/** A message with its `backticked` parts as Code; a backtick without a partner stays as it is. */
export function CodeText({ text }: CodeTextProps): ReactNode {
  return text.split(/`([^`]+)`/).map((part, i) => (i % 2 ? <Code key={i}>{part}</Code> : part));
}
CodeText.displayName = "CodeText";
