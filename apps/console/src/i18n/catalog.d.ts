declare module "virtual:kaeso-catalog/*" {
  export const shell: Readonly<Record<string, string>>;
  export const errors: () => Promise<{ default: Readonly<Record<string, string>> }>;
  export const late: () => Promise<{ default: Readonly<Record<string, string>> }>;
  export const routes: Readonly<Record<string, () => Promise<{ default: Readonly<Record<string, string>> }>>>;
}
