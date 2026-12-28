import { Button, CopyButton, Dialog, Field, Link, OTPInput, QRCode, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const URI = "otpauth://totp/Kaeso:owner%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Kaeso";
const PAGE = "https://accounts.example.com/device?user_code=ABCD-EFGH";

export const meta = {
  title: "QRCode",
  description: "Takes something from this screen to a phone: a key for an authenticator app, or a page to sign in on.",
  group: "Requests and routes",
  entry: "qr-code",
  import: "QRCode",
  a11y: [
    "The code is an image, and its label says what scanning it does, not what it holds.",
    "Who can't scan, or holds the phone in their hand already, needs the same beside it: the value to copy, and a link that opens it on this device.",
    "Once the code has run out, say so in words too: the button in its place says only what to do.",
  ],
  dos: ["Keep the value short, such as an address without what it doesn't need: a phone reads a code with few squares sooner."],
  donts: ["Don't leave a code standing that leads nowhere any more: whoever scans it learns only on the phone that it ran out."],
  instead: [
    { when: "A page that opens on this device", use: "link" },
    { when: "A value to paste somewhere else on this device", use: "copy-button" },
    { when: "The digits an authenticator app shows", use: "otp-input" },
  ],
};
export const examples = [{ id: "authenticator", title: "Authenticator setup", fn: "Authenticator", minHeight: 460 }];
export const conditions = [
  { name: "Still loading", fn: "Waiting" },
  { name: "Run out, with the way to a new one", fn: "Expired" },
];

export function Authenticator() {
  return (
    <Dialog
      inline
      size="md"
      title="Set up two-factor authentication"
      description="Add Kaeso to an authenticator app, then enter the 6-digit code it shows."
      footer={<Button>Cancel</Button>}
    >
      <div className="flex flex-col gap-16">
        <div className="flex flex-col items-start gap-20 sm:flex-row">
          <QRCode value={URI} label="QR code to add Kaeso to an authenticator app" />
          <div className="flex min-w-0 flex-col gap-12">
            <Text variant="small" tone="secondary">
              Scan the code with the app, or enter the setup key.
            </Text>
            <Field label="Setup key">
              <div className="flex items-center gap-8">
                <Text mono>JBSW Y3DP EHPK 3PXP</Text>
                <CopyButton value="JBSWY3DPEHPK3PXP" label="Copy setup key" size="xs" />
              </div>
            </Field>
            <Text variant="small" tone="secondary">
              <Link href={URI}>Open in an authenticator app on this device</Link>
            </Text>
          </div>
        </div>
        <Field label="Code from the app">
          <OTPInput aria-label="Code from the app" />
        </Field>
      </div>
    </Dialog>
  );
}
export function Waiting() {
  return <QRCode label="QR code to open the sign-in page" />;
}
export function Expired() {
  return <QRCode value={PAGE} label="QR code to open the sign-in page" expired={<Button size="sm">Get a new code</Button>} />;
}
export function States() {
  return (
    <>
      <StateSection title="An address">
        <QRCode value={PAGE} label="QR code to open the sign-in page" />
      </StateSection>
      <StateSection title="Still loading">
        <Waiting />
      </StateSection>
      <StateSection title="Run out">
        <Expired />
      </StateSection>
      <StateSection title="A very long value">
        <QRCode value={`${PAGE}&next=${"settings/account/security/".repeat(10)}`} label="QR code of a long address" />
      </StateSection>
    </>
  );
}
