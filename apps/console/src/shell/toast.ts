import { createElement, type ReactNode } from "react";
import { CodeText } from "~/kaeso/code-text";
import type { ToastOptions } from "@logicplanes/kaeso-ui";

let toasterMounted: () => void;
let isMounted = false;
let mounted = new Promise<void>((resolve) => (toasterMounted = resolve));

export const markToasterMounted = () => {
  isMounted = true;
  toasterMounted();
  return () => {
    isMounted = false;
    mounted = new Promise<void>((resolve) => (toasterMounted = resolve));
  };
};

export const toasterIsMounted = () => isMounted;

let wanted: (() => void) | undefined;

let ask!: () => void;
const asked = new Promise<void>((resolve) => {
  ask = resolve;
});
/** When the first notice is there to be shown. */
export const firstToast = (): Promise<void> => asked;

/** Calls `load` with the next notice, while nothing that shows it is there. */
export const onToastWanted = (load: () => void) => (wanted = load);

// Once the notices stand their code is in, so a notice waits for them alone.
const toastModule = async () => {
  ask();
  wanted?.();
  wanted = undefined;
  await mounted;
  return import("@logicplanes/kaeso-ui/toast");
};
const load = () => toastModule().then((m) => m.toast);

type Tone = "success" | "error" | "warning";
const withCode = (text: ReactNode) => (typeof text === "string" && text.includes("`") ? createElement(CodeText, { text }) : text);
const show = (tone: Tone | null, title: ReactNode, options?: ToastOptions) => {
  const shown = withCode(title);
  const o = options?.description === undefined ? options : { ...options, description: withCode(options.description) };
  void load().then((t) => (tone ? t[tone](shown, o) : t(shown, o)));
};

export const toast = Object.assign((title: ReactNode, options?: ToastOptions) => show(null, title, options), {
  success: (title: ReactNode, options?: ToastOptions) => show("success", title, options),
  error: (title: ReactNode, options?: ToastOptions) => show("error", title, options),
  warning: (title: ReactNode, options?: ToastOptions) => show("warning", title, options),
  dismiss: (id?: string) => void load().then((t) => t.dismiss(id)),
});

export function progressToast(id: string, title: ReactNode, options: { reserve: ReactNode[]; action: { label: string; onClick: () => void } }): void {
  void toastModule().then((m) =>
    m.toastManager.add({
      id,
      title,
      type: "loading",
      timeout: 0,
      data: { reserve: options.reserve },
      actionProps: { children: options.action.label, onClick: options.action.onClick },
    }),
  );
}

export const updateProgressToast = (id: string, title: ReactNode) => void toastModule().then((m) => m.toastManager.update(id, { title }));

export const closeToast = (id: string) => void toastModule().then((m) => m.toastManager.close(id));
