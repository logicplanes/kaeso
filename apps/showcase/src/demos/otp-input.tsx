import { useState } from "react";
import { Button, OTPInput } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";
import { StateGrid } from "~/lib/state-grid";

export const meta = {
  title: "OTPInput",
  description: "Takes the short code from an authenticator app when somebody signs in or confirms that it's them.",
  keyboard: [
    ["0–9", "Types a digit and goes to the next place"],
    ["Backspace", "Takes out the digit before, or the chosen one"],
    ["← →", "Goes from digit to digit; typing replaces the chosen one"],
    ["Home, End", "Goes to the first digit, or behind the last one"],
  ],
  group: "Fields",
  entry: "input",
  import: "OTPInput",
  a11y: [
    'One real input with autocomplete="one-time-code", so the browser can offer the code and a screen reader reads one field, not six.',
    "Takes label, description and error like Input; without a label it is named “Verification code”.",
    "A code is found in what was copied: with a space or a dash in it, or in the middle of a sentence.",
    "While the code is checked, the field keeps the focus and is marked busy; a refused code is replaced by the next digit typed.",
  ],
  instead: [
    { when: "A recovery code, a password or a key", use: "input" },
    { when: "An amount or a limit", use: "number-input" },
    { when: "The code to scan when the app is set up", use: "qr-code" },
  ],
};
export const examples = [
  { id: "sign-in", title: "Two-step verification", fn: "SignIn" },
  { id: "by-itself", title: "Checked with the last digit", fn: "ByItself" },
];
export function SignIn() {
  const [code, setCode] = useState("418");
  return (
    <form className="flex w-360 max-w-full flex-col gap-16" onSubmit={(e) => e.preventDefault()}>
      <OTPInput label="Code from your authenticator app" value={code} onValueChange={setCode} />
      <Button type="submit" variant="primary" size="xl" fullWidth disabled={code.length < 6} disabledReason="Enter the 6-digit code">
        Verify
      </Button>
    </form>
  );
}
export function ByItself() {
  const [code, setCode] = useState("");
  const [state, setState] = useState<"typing" | "checking" | "refused">("typing");
  const check = () => {
    setState("checking");
    setTimeout(() => setState("refused"), 1500);
  };
  return (
    <div className="w-360 max-w-full">
      <OTPInput
        label="Code from the app"
        description="Any six digits show what happens when a code is refused."
        value={code}
        onValueChange={(value) => {
          setCode(value);
          setState("typing");
        }}
        onComplete={check}
        loading={state === "checking"}
        error={state === "refused" ? "That code didn't work." : undefined}
      />
    </div>
  );
}
export const kinds = [
  { name: "Four digits", says: "for a code somebody reads out", fn: "Four" },
  { name: "Eight digits", says: "for a code that comes by email", fn: "Eight" },
];
export const conditions = [
  { name: "Being checked", fn: "Checking" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off", fn: "Off" },
];
export function Four() {
  return (
    <div className="w-240">
      <OTPInput label="Pairing code" length={4} defaultValue="0915" />
    </div>
  );
}
export function Eight() {
  return (
    <div className="w-320 max-w-full">
      <OTPInput label="Code from the email" length={8} defaultValue="41820793" />
    </div>
  );
}
export function Checking() {
  return (
    <div className="w-320 max-w-full">
      <OTPInput label="Code from the app" loading defaultValue="418207" />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-320 max-w-full">
      <OTPInput label="Code from the app" defaultValue="418207" error="That code didn't work." />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-320 max-w-full">
      <OTPInput label="Code from the app" disabled />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={[
          { label: "Half", id: "half", value: "418" },
          { label: "Full", id: "full", value: "418207" },
        ]}
        states={[
          { label: "Rest", id: "rest", props: {} },
          { label: "Hover", id: "hover", props: { "data-force": "hover" } },
          { label: "Focus", id: "focus", props: { "data-force": "focus" } },
          { label: "Invalid", id: "invalid", props: { invalid: true } },
          { label: "Being checked", id: "loading", props: { loading: true } },
          { label: "Disabled", id: "disabled", props: { disabled: true } },
          { label: "Read-only", id: "read-only", props: { readOnly: true } },
        ]}
        render={(k, p) => (
          <div className="w-240">
            <OTPInput aria-label="Verification code" defaultValue={k.value} {...p} />
          </div>
        )}
      />
      <StateSection title="Lengths and widths">
        <div className="flex flex-col items-start gap-16">
          <OTPInput aria-label="Empty" />
          <OTPInput aria-label="Small" size="sm" defaultValue="41" />
          <OTPInput aria-label="Four digits" length={4} defaultValue="0915" />
          <OTPInput aria-label="Eight digits" length={8} defaultValue="41820793" />
          <div className="w-240">
            <OTPInput aria-label="Eight digits in a 240px column" length={8} defaultValue="41820793" />
          </div>
        </div>
      </StateSection>
    </>
  );
}
