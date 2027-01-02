import { Children, forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { NavWordmark } from "../logo/nav-wordmark.js";

export const AuthLayout = forwardRef<
  HTMLDivElement,
  { title: ReactNode; description?: ReactNode | undefined; children?: ReactNode | undefined; footer?: ReactNode | undefined; className?: string | undefined }
>(function AuthLayout({ title, description, children, footer, className }, ref) {
  return (
    <div ref={ref} className={cn("relative flex min-h-dvh flex-col items-center bg-panel px-16 py-64 text-fg", className)}>
      <div className="absolute top-0 left-0 mt-8 flex h-52 items-center px-16 sm:px-28">
        <NavWordmark />
      </div>
      <div className="flex w-full max-w-auth flex-1 flex-col justify-center">
        <h1 className="text-center text-title-lg font-semibold text-fg text-balance wrap-break-word">{title}</h1>
        {description && <p className="mt-8 text-center text-body-lg font-regular text-fg-secondary text-pretty wrap-break-word">{description}</p>}
        {Children.toArray(children).length > 0 && <div className="mt-24 flex flex-col gap-16">{children}</div>}
      </div>
      {footer && <div className="mt-48 w-full max-w-auth text-center text-small text-fg-secondary text-pretty">{footer}</div>}
    </div>
  );
});
AuthLayout.displayName = "AuthLayout";
