import { useState } from "react";
import { Banner, Button, Input, Loader, Select, Spinner, Text, icons } from "@logicplanes/kaeso-ui";
import { StateMatrix, StateRow, StateCell, StateSection } from "~/lib/states";

export const meta = {
  title: "Loader",
  description: "Says that something is under way where nobody knows yet what will come of it: an address being checked, a page being opened.",
  group: "Small marks",
  entry: "loader",
  import: "Loader, Spinner, useDelayedLoading",
  a11y: [
    "A status: its words, or “Loading”, are read out when it shows.",
    "Inside a button or a field the spinner is silent: the control itself says that it is busy.",
    "With reduced motion the ring holds still and the light passes from one part to the next.",
  ],
  instead: [
    { when: "The shape of what comes is known", use: "skeleton" },
    { when: "It is known how much of the work is done", use: "meter" },
    { when: "Somebody pressed a button: it shows that by itself", use: "button" },
    { when: "What is being waited for needs a sentence of its own", use: "banner" },
  ],
};
export const examples = [
  { id: "checking", title: "Beside its words", fn: "Checking" },
  {
    id: "delayed",
    title: "Quick and slow work",
    fn: "Delayed",
    description: "What is done in a moment shows no spinner. What takes longer shows one, long enough to be seen.",
  },
];
export const kinds = [
  { name: "With words", says: "for something small on a page or in a dialog", fn: "WithWords" },
  { name: "Alone", says: "where a page or an area says already what it is", fn: "Alone" },
  { name: "In a button", says: "in the place of its icon or its word", fn: "InAButton" },
  { name: "In a field", says: "in the place of its arrow", fn: "InAField" },
  { name: "In a message", says: "in the place of its icon, while it waits for somebody", fn: "InAMessage" },
];
export const conditions = [
  { name: "Beside small text", fn: "Small" },
  { name: "Many words, little room", fn: "Narrow" },
];
export function Checking() {
  return (
    <div className="flex w-360 max-w-full flex-col gap-16">
      <Input label="Address" defaultValue="https://mcp.example.com/mcp" />
      <Loader label="Checking the address…" />
    </div>
  );
}
export function Delayed() {
  const [working, setWorking] = useState<"quick" | "slow" | null>(null);
  const work = (kind: "quick" | "slow", ms: number) => {
    setWorking(kind);
    setTimeout(() => setWorking(null), ms);
  };
  return (
    <div className="flex flex-wrap items-center gap-12">
      <Button leadingIcon={icons.refresh} loading={working === "quick"} onClick={() => work("quick", 150)}>
        Quick sync
      </Button>
      <Button leadingIcon={icons.refresh} loading={working === "slow"} onClick={() => work("slow", 1800)}>
        Slow sync
      </Button>
    </div>
  );
}
export function WithWords() {
  return <Loader label="Listing the server's tools…" />;
}
export function Alone() {
  return (
    <div className="flex flex-col items-center gap-24">
      <Text variant="title-sm">Opening the invitation…</Text>
      <Loader size="lg" label="Looking up the invitation" hideLabel />
    </div>
  );
}
export function InAButton() {
  return (
    <div className="flex flex-wrap items-center gap-8">
      <Button loading leadingIcon={icons.refresh}>
        Sync models
      </Button>
      <Button variant="primary" loading>
        Save
      </Button>
    </div>
  );
}
export function InAField() {
  return <Select aria-label="Role" loading className="w-160" defaultValue="developer" options={[{ value: "developer", label: "Developer" }]} />;
}
export function InAMessage() {
  return (
    <div className="w-440 max-w-full">
      <Banner loading>Waiting for the first event; use the client once.</Banner>
    </div>
  );
}
export function Small() {
  return <Loader size="xs" label="Checking what changes…" className="text-small" />;
}
export function Narrow() {
  return (
    <div className="w-200 max-w-full">
      <Loader label="Waiting for the sign-in in the new tab…" />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateMatrix title="Sizes and tones" columns={["xs · 14", "sm · 16", "md · 20", "lg · 24"]}>
        {(["current", "secondary", "tertiary"] as const).map((tone) => (
          <StateRow key={tone} label={tone}>
            {(["xs", "sm", "md", "lg"] as const).map((size) => (
              <StateCell key={size} id={`${tone}-${size}`}>
                <span className={tone === "current" ? "flex text-fg" : tone === "secondary" ? "flex text-fg-secondary" : "flex text-fg-tertiary"}>
                  <Spinner size={size} />
                </span>
              </StateCell>
            ))}
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="In controls (busy, after the delay)">
        <div className="flex flex-wrap items-center gap-12">
          <Button variant="primary" loading>
            Save changes
          </Button>
          <Button loading leadingIcon={icons.refresh}>
            Syncing models
          </Button>
          <Button variant="danger" loading>
            Delete key
          </Button>
          <Button variant="ghost" size="xs" loading leadingIcon={icons.refresh}>
            Retry
          </Button>
          <Button variant="primary" size="xl" loading>
            Continue
          </Button>
        </div>
      </StateSection>
      <StateSection title="Labels">
        <div className="flex flex-col gap-12">
          <Loader label="Checking the address…" delay={false} />
          <Small />
          <Narrow />
          <Loader label="Adresse wird geprüft…" delay={false} />
          <Loader size="lg" label="Loading request logs" hideLabel delay={false} />
          <span className="flex items-center gap-8 text-small text-fg-tertiary">
            Waiting out the delay: <Loader label="Checking the address…" delay={600000} />
          </span>
        </div>
      </StateSection>
      <StateSection title="On fills">
        <div className="flex flex-wrap items-center gap-12">
          {["bg-fill-1", "bg-fill-2", "bg-raised shadow-xs", "material-primary"].map((c) => (
            <span key={c} className={`flex size-48 items-center justify-center rounded-well ${c}`}>
              <Spinner size="lg" />
            </span>
          ))}
        </div>
      </StateSection>
    </>
  );
}
