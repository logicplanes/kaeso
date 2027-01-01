import { KeyDisplay, StatusCode, RequestTimeline } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "KeyDisplay",
  description: "Kaeso's identities: a redacted key with its state, an HTTP status, a request's timing.",
  group: "Small marks",
  entry: "kaeso",
  import: "KeyDisplay, StatusCode, RequestTimeline",
  a11y: ["Status codes carry their phrase for screen readers."],
};
export const examples = [
  { id: "keys", title: "KeyDisplay", fn: "Keys" },
  { id: "status", title: "StatusCode and RequestTimeline", fn: "Status" },
];
export function Keys() {
  return (
    <div className="flex flex-col gap-12">
      {keys.slice(0, 4).map((k) => (
        <KeyDisplay key={k.id} redacted={k.redacted} state={k.state} access={k.access} />
      ))}
      <KeyDisplay redacted="sk-kso-Rt82Vn…3c1d" access="both" />
    </div>
  );
}
export function Status() {
  return (
    <div className="flex flex-col gap-16">
      <div className="flex gap-16">
        <StatusCode code={200} />
        <StatusCode code={429} />
        <StatusCode code={502} showText />
      </div>
      <RequestTimeline ttfbMs={412} totalMs={1840} />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Keys: every state, access in one outline style">
        <div className="flex flex-col gap-12">
          {(["active", "disabled", "expired", "archived"] as const).map((state) => (
            <KeyDisplay key={state} redacted="sk-kso-AbC123…wxyz" state={state} access={state === "archived" ? "both" : "inference"} />
          ))}
          <KeyDisplay redacted="sk-kso-Pl4tf0…rm42" access="platform" />
          <div className="w-240">
            <KeyDisplay redacted="sk-kso-AbC123def456ghi789…wxyz" state="expired" access="inference" />
          </div>
        </div>
      </StateSection>
      <StateSection title="Status">
        <Status />
      </StateSection>
      <StateSection title="StatusCode with keyboard focus: a ring around a code whose phrase is in its tooltip; a code without a phrase takes no focus">
        <div className="flex gap-16">
          <StatusCode code={200} data-force="focus" />
          <StatusCode code={429} data-force="focus" />
          <StatusCode code={503} data-force="focus" />
          <StatusCode code={599} />
        </div>
      </StateSection>
      <StateSection title="RequestTimeline at 160px, 240px and full: each time over its label, the same height whatever the times">
        <div className="flex flex-col gap-24">
          <div className="flex flex-wrap items-start gap-24">
            <RequestTimeline ttfbMs={412} totalMs={1840} width={160} />
            <RequestTimeline ttfbMs={10054} totalMs={125532} width={160} />
            <RequestTimeline ttfbMs={412} totalMs={1840} />
          </div>
          <div className="w-full max-w-480">
            <RequestTimeline ttfbMs={1054} totalMs={15532} width="full" />
          </div>
        </div>
      </StateSection>
    </>
  );
}
