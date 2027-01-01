import type { ReactNode } from "react";
import { AuthLayout, Button, Input, Link } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "AuthLayout",
  description: "The page people see before they are in: signing in, setting up, an invitation, a link that no longer works.",
  group: "Frame",
  entry: "section",
  import: "AuthLayout",
  variants: "SECTION",
  a11y: ["The title is the page's first heading; put the page's `main` around it."],
  instead: [
    { when: "Every page after signing in", use: "app-frame" },
    { when: "A question over a page people are on", use: "dialog" },
  ],
};
export const examples = [{ id: "auth", title: "Signing in", fn: "Auth", minHeight: 640 }];
export const kinds = [
  { name: "With another way in", says: "under the form", fn: "WithAWayOn", wide: true },
  { name: "Words alone", says: "when there is nothing to fill in", fn: "WordsAlone", wide: true },
];

export function Auth() {
  return (
    <div className="h-640 w-full overflow-hidden rounded-frame shadow-frame">
      <AuthLayout title="Sign in to Kaeso" description="Use the account your administrator created." className="min-h-full">
        <Input label="Email" size="xl" placeholder="ada@northwind.example" />
        <Input label="Password" size="xl" type="password" />
        <Button variant="primary" size="xl" fullWidth>
          Sign in
        </Button>
      </AuthLayout>
    </div>
  );
}
function Page({ children }: { children: ReactNode }) {
  return <div className="h-400 w-full overflow-hidden rounded-frame shadow-frame">{children}</div>;
}
export function WithAWayOn() {
  return (
    <Page>
      <AuthLayout
        title="Join Northwind Labs"
        description="Ada Okafor invited you as a developer."
        footer={<Link href="#">Sign in instead</Link>}
        className="min-h-full"
      >
        <Button variant="primary" size="xl" fullWidth>
          Accept the invitation
        </Button>
      </AuthLayout>
    </Page>
  );
}
export function WordsAlone() {
  return (
    <Page>
      <AuthLayout title="This link doesn't work" description="Ask whoever shared it for a new one." className="min-h-full" />
    </Page>
  );
}
export function States() {
  return (
    <StateSection title="Signing in, an invitation, words alone">
      <div className="flex w-640 flex-col gap-40">
        <Auth />
        <WithAWayOn />
        <WordsAlone />
      </div>
    </StateSection>
  );
}
