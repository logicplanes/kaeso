import { forwardRef, type ButtonHTMLAttributes } from "react";
import { cn } from "@logicplanes/taso/utils";
import { Icon, type IconData } from "@logicplanes/taso/icon";
import { Spinner, useDelayedLoading } from "@logicplanes/taso/loader";

export interface TextActionProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  loading?: boolean | undefined;
  quiet?: boolean | undefined;
  trailingIcon?: IconData | undefined;
}

export const TextAction = forwardRef<HTMLButtonElement, TextActionProps>(function TextAction(
  { loading = false, quiet = false, trailingIcon, className, onClick, children, ...props },
  ref,
) {
  const spins = useDelayedLoading(loading);
  return (
    <button
      ref={ref}
      type="button"
      className={cn(
        "relative -mx-2 inline-flex max-w-full cursor-pointer items-center gap-8 rounded-code px-2 text-start outline-offset-0 transition-control focus-ring tap-target active:opacity-60",
        quiet
          ? "underline decoration-1 underline-offset-3 hover:decoration-current text-fg-secondary decoration-transparent hover:text-fg"
          : "font-medium text-fg hover:opacity-60",
        className,
      )}
      {...props}
      {...(loading ? { "aria-busy": true, "aria-disabled": true } : {})}
      onClick={loading ? undefined : onClick}
    >
      {children}
      {trailingIcon && <Icon icon={trailingIcon} size="sm" className="text-fg-tertiary" />}
      {spins && (
        <span className="absolute start-full flex">
          <Spinner size="sm" />
        </span>
      )}
    </button>
  );
});
TextAction.displayName = "TextAction";
